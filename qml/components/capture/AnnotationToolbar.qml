import QtQuick
import QtQuick.Layouts
import "../../theme"

// Exact v1 top annotation toolbar: Close | Undo / Redo | 10 drawing tools | Color swatch | Size S/M/L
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

    readonly property bool hovered: annoHover.hovered
    HoverHandler { id: annoHover }
    MouseArea { anchors.fill: parent }

    RowLayout {
        id: annoRow
        anchors.centerIn: parent
        spacing: 4

        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 10
            color: "transparent"
            Rectangle {
                anchors.fill: parent; radius: 10
                color: Theme.alpha(Theme.fgSurface, 0.10)
                opacity: closeToolM.containsMouse ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
            }
            Text { anchors.centerIn: parent; text: "󰅖"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
            MouseArea { id: closeToolM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: annoBar.shot.closeClean() }
        }

        Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 18; color: Theme.glassBorder; Layout.leftMargin: 2; Layout.rightMargin: 2 }

        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 10
            color: "transparent"
            opacity: annoBar.shot.annotations.length > 0 ? 1.0 : 0.35
            Rectangle {
                anchors.fill: parent; radius: 10
                color: Theme.alpha(Theme.fgSurface, 0.10)
                opacity: (undoM.containsMouse && annoBar.shot.annotations.length > 0) ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
            }
            Text { anchors.centerIn: parent; text: "󰕌"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
            MouseArea { id: undoM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: annoBar.shot.undoAnnotation() }
        }

        Rectangle {
            Layout.preferredWidth: 32; Layout.preferredHeight: 32; radius: 10
            color: "transparent"
            opacity: annoBar.shot.redoStack.length > 0 ? 1.0 : 0.35
            Rectangle {
                anchors.fill: parent; radius: 10
                color: Theme.alpha(Theme.fgSurface, 0.10)
                opacity: (redoM.containsMouse && annoBar.shot.redoStack.length > 0) ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
            }
            Text { anchors.centerIn: parent; text: "󰑎"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 15 }
            MouseArea { id: redoM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: annoBar.shot.redoAnnotation() }
        }

        Rectangle { Layout.preferredWidth: 1; Layout.preferredHeight: 18; color: Theme.glassBorder; Layout.leftMargin: 2; Layout.rightMargin: 2 }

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
                color: "transparent"
                scale: tM.pressed ? 0.90 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                Rectangle {
                    anchors.fill: parent; radius: 11
                    color: active ? Theme.primary : Theme.alpha(Theme.fgSurface, 0.10)
                    opacity: (active || tM.containsMouse) ? 1.0 : 0.0
                    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }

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
                color: annoBar.shot.contrastColor(annoBar.shot.activeColor)
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: annoBar.shot.colorPickerOpen = !annoBar.shot.colorPickerOpen
            }
        }

        Rectangle {
            Layout.preferredWidth: 30
            Layout.preferredHeight: 30
            radius: 9
            color: "transparent"
            Rectangle {
                anchors.fill: parent; radius: 9
                color: Theme.alpha(Theme.fgSurface, 0.10)
                opacity: szM.containsMouse ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
            }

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
