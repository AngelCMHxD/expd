import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Rectangle {
    id: bottomToolbar
    required property var shot
    anchors.bottom: parent.bottom
    anchors.horizontalCenter: parent.horizontalCenter
    anchors.bottomMargin: 28
    height: 52
    width: barRow.implicitWidth + 18
    radius: 26
    color: Theme.glassSurfaceHigh
    border.width: 1
    border.color: Theme.glassBorder
    opacity: (bottomToolbar.shot.bottomBarNear && !toolbarHover.hovered) ? 0.28 : 1.0
    Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutQuad } }

    HoverHandler {
        id: toolbarHover
    }

    MouseArea {
        anchors.fill: parent
    }

    RowLayout {
        id: barRow
        anchors.centerIn: parent
        spacing: 8

        // Delay retake button
        Rectangle {
            Layout.preferredHeight: 36
            Layout.preferredWidth: 36
            radius: 18
            color: bottomToolbar.shot.delayPopupOpen ? Theme.primaryContainer : (delayBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
            Text {
                anchors.centerIn: parent
                text: "󰔛"
                color: bottomToolbar.shot.delayPopupOpen ? Theme.fgPrimaryContainer : Theme.fgSurface
                font.family: Theme.fontMono
                font.pixelSize: 16
            }
            MouseArea {
                id: delayBtnM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: bottomToolbar.shot.delayPopupOpen = !bottomToolbar.shot.delayPopupOpen
            }
        }

        // Full screen button
        Rectangle {
            Layout.preferredHeight: 36
            Layout.preferredWidth: fullRow.implicitWidth + 22
            radius: 18
            color: fullM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            Row {
                id: fullRow
                anchors.centerIn: parent
                spacing: 6
                Text { text: "󰊓"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text { text: "Full screen"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            }
            MouseArea {
                id: fullM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: bottomToolbar.shot.selectFullScreen()
            }
        }

        // Copy button
        Rectangle {
            Layout.preferredHeight: 36
            Layout.preferredWidth: copyRow.implicitWidth + 22
            radius: 18
            color: copyM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
            Row {
                id: copyRow
                anchors.centerIn: parent
                spacing: 6
                Text { text: "󰆏"; color: copyM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text { text: "Copy"; color: copyM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
            }
            MouseArea {
                id: copyM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: bottomToolbar.shot.capture("copy")
            }
        }

        // Save button (primary M3E action)
        Rectangle {
            Layout.preferredHeight: 36
            Layout.preferredWidth: saveRow.implicitWidth + 22
            radius: 18
            color: Theme.primary
            Row {
                id: saveRow
                anchors.centerIn: parent
                spacing: 6
                Text { text: "󰆓"; color: Theme.fgPrimary; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text { text: "Save"; color: Theme.fgPrimary; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: bottomToolbar.shot.capture("save")
            }
        }

        // Cancel button
        Rectangle {
            Layout.preferredWidth: 36
            Layout.preferredHeight: 36
            radius: 18
            color: cancelM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
            Text { anchors.centerIn: parent; text: "󰅖"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea {
                id: cancelM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: ShellState.closeOverlay()
            }
        }
    }
}
