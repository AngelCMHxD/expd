import QtQuick
import QtQuick.Layouts
import "../../theme"

// Exact v1 bottom action toolbar: Full screen | Copy | Save (or Record) | Cancel,
// smoothly fading when the selection approaches the bottom edge.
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

    readonly property bool hovered: toolbarHover.hovered
    HoverHandler { id: toolbarHover }
    MouseArea { anchors.fill: parent }

    RowLayout {
        id: barRow
        anchors.centerIn: parent
        spacing: 8

        // Delay / Retake button (screenshot mode)
        Rectangle {
            visible: bottomToolbar.shot.mode === "screenshot"
            Layout.preferredWidth: 36
            Layout.preferredHeight: 36
            radius: 18
            color: bottomToolbar.shot.delayPopupOpen ? Theme.primaryContainer : Theme.surfaceContainerHigh
            scale: delayBtnM.pressed ? 0.92 : 1.0
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

            Rectangle {
                anchors.fill: parent
                radius: 18
                color: Theme.alpha(Theme.fgSurface, 0.10)
                opacity: (!bottomToolbar.shot.delayPopupOpen && delayBtnM.containsMouse) ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
            }

            Text {
                anchors.centerIn: parent
                text: "󰔛"
                color: bottomToolbar.shot.delayPopupOpen ? Theme.fgPrimaryContainer : Theme.fgSurface
                font.family: Theme.fontMono
                font.pixelSize: 15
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
            scale: fullM.pressed ? 0.94 : 1.0
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Row {
                id: fullRow
                anchors.centerIn: parent
                spacing: 6
                Text { text: "󰊓"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text { text: "Full screen"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            }
            MouseArea { id: fullM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bottomToolbar.shot.triggerFullScreen() }
        }

        // Copy button (screenshot)
        Rectangle {
            visible: bottomToolbar.shot.mode === "screenshot"
            Layout.preferredHeight: 36
            Layout.preferredWidth: copyRow.implicitWidth + 22
            radius: 18
            color: Theme.surfaceContainerHigh
            scale: copyM.pressed ? 0.94 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                color: Theme.primaryContainer
                opacity: copyM.containsMouse ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            }
            Row {
                id: copyRow
                anchors.centerIn: parent
                spacing: 6
                Text { text: "󰆏"; color: copyM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text { text: "Copy"; color: copyM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
            }
            MouseArea { id: copyM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bottomToolbar.shot.commitScreenshot(false, true) }
        }

        // Save button (primary M3E action)
        Rectangle {
            visible: bottomToolbar.shot.mode === "screenshot"
            Layout.preferredHeight: 36
            Layout.preferredWidth: saveRow.implicitWidth + 22
            radius: 18
            color: saveM.containsMouse ? Qt.lighter(Theme.primary, 1.08) : Theme.primary
            scale: saveM.pressed ? 0.94 : 1.0
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Row {
                id: saveRow
                anchors.centerIn: parent
                spacing: 6
                Text { text: "󰆓"; color: Theme.fgPrimary; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text { text: "Save"; color: Theme.fgPrimary; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
            }
            MouseArea { id: saveM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bottomToolbar.shot.commitScreenshot(true, bottomToolbar.shot.autoCopy) }
        }

        // Record button (record mode)
        Rectangle {
            visible: bottomToolbar.shot.mode === "record"
            Layout.preferredHeight: 36
            Layout.preferredWidth: recRow.implicitWidth + 22
            radius: 18
            color: recM.containsMouse ? "#FF6B6B" : "#E5484D"
            scale: recM.pressed ? 0.94 : 1.0
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Row {
                id: recRow
                anchors.centerIn: parent
                spacing: 6
                Text { text: "󰑊"; color: "#FFFFFF"; font.family: Theme.fontMono; font.pixelSize: 15 }
                Text { text: "Start Recording"; color: "#FFFFFF"; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.DemiBold }
            }
            MouseArea { id: recM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bottomToolbar.shot.commitRecord() }
        }

        // Cancel button
        Rectangle {
            Layout.preferredWidth: 36
            Layout.preferredHeight: 36
            radius: 18
            color: "transparent"
            scale: cancelM.pressed ? 0.92 : 1.0
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Rectangle {
                anchors.fill: parent; radius: 18
                color: Theme.alpha(Theme.fgSurface, 0.10)
                opacity: cancelM.containsMouse ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
            }
            Text { anchors.centerIn: parent; text: "󰅖"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 16 }
            MouseArea { id: cancelM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bottomToolbar.shot.closeClean() }
        }
    }
}
