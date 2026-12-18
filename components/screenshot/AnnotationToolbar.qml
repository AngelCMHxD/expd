import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Rectangle {
    id: annoBar
    required property var shot
    anchors.top: parent.top
    anchors.horizontalCenter: parent.horizontalCenter
    anchors.topMargin: 18
    height: 46
    width: annoRow.implicitWidth + 20
    radius: 23
    color: Theme.glassSurfaceHigh
    border.width: 1
    border.color: Theme.glassBorder

    MouseArea { anchors.fill: parent }

    RowLayout {
        id: annoRow
        anchors.centerIn: parent
        spacing: 4

        // Close
        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 10
            color: closeToolM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
            Text { anchors.centerIn: parent; text: "󰅖"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
            MouseArea { id: closeToolM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ShellState.closeOverlay() }
        }

        Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 18; color: Theme.glassBorder; Layout.leftMargin: 2; Layout.rightMargin: 2 }

        // Undo / Redo
        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 10
            color: undoM.containsMouse && annoBar.shot.annotations.length > 0 ? Theme.surfaceContainerHighest : "transparent"
            opacity: annoBar.shot.annotations.length > 0 ? 1.0 : 0.35
            Text { anchors.centerIn: parent; text: "󰕌"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
            MouseArea { id: undoM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: annoBar.shot.undoAnnotation() }
        }

        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 10
            color: redoM.containsMouse && annoBar.shot.redoStack.length > 0 ? Theme.surfaceContainerHighest : "transparent"
            opacity: annoBar.shot.redoStack.length > 0 ? 1.0 : 0.35
            Text { anchors.centerIn: parent; text: "󰑎"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
            MouseArea { id: redoM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: annoBar.shot.redoAnnotation() }
        }

        Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 18; color: Theme.glassBorder; Layout.leftMargin: 2; Layout.rightMargin: 2 }

        // Drawing tools
        Repeater {
            model: [
                { id: "select",      icon: "󰩭" },
                { id: "pen",         icon: "󰏫" },
                { id: "highlighter", icon: "󰸱" },
                { id: "line",        icon: "󰕞" },
                { id: "arrow",       icon: "󰁛" },
                { id: "rect",        icon: "󰄱" },
                { id: "ellipse",     icon: "󰝦" },
                { id: "text",        icon: "󰗊" },
                { id: "number",      icon: "󰎠" },
                { id: "eraser",      icon: "󰇾" }
            ]

            delegate: Rectangle {
                required property var modelData
                readonly property bool active: annoBar.shot.activeTool === modelData.id
                Layout.preferredWidth: 34
                Layout.preferredHeight: 34
                radius: 11
                color: active ? Theme.primary : (tM.containsMouse ? Theme.surfaceContainerHighest : "transparent")
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: modelData.icon
                    color: active ? Theme.fgPrimary : Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }

                MouseArea {
                    id: tM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: annoBar.shot.activeTool = modelData.id
                }
            }
        }

        Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 18; color: Theme.glassBorder; Layout.leftMargin: 2; Layout.rightMargin: 2 }

        // Color swatch picker button
        Rectangle {
            Layout.preferredWidth: 30
            Layout.preferredHeight: 30
            radius: 9
            color: annoBar.shot.activeColor
            border.width: 2
            border.color: annoBar.shot.colorPickerOpen ? Theme.primary : Theme.glassBorder

            Rectangle {
                anchors.centerIn: parent
                width: annoBar.shot.strokeWidth <= 3 ? 6 : (annoBar.shot.strokeWidth <= 6 ? 9 : 12)
                height: width
                radius: width / 2
                color: annoBar.shot.activeColor === "#111827" ? "#FFFFFF" : "#111827"
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: annoBar.shot.colorPickerOpen = !annoBar.shot.colorPickerOpen
            }
        }

        // Stroke size cycle (S / M / L)
        Rectangle {
            Layout.preferredWidth: 30
            Layout.preferredHeight: 30
            radius: 9
            color: szM.containsMouse ? Theme.surfaceContainerHighest : "transparent"

            Text {
                anchors.centerIn: parent
                text: annoBar.shot.strokeWidth <= 3 ? "S" : (annoBar.shot.strokeWidth <= 6 ? "M" : "L")
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Bold
            }

            MouseArea {
                id: szM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: annoBar.shot.strokeWidth = annoBar.shot.strokeWidth <= 3 ? 6 : (annoBar.shot.strokeWidth <= 6 ? 10 : 3)
            }
        }
    }
}
