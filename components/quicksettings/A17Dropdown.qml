import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Item {
    id: dd
    property var options: []      // [{ val: "...", label: "..." }]
    property string currentValue: ""
    property bool disabled: false
    property bool open: false
    signal picked(string val)

    readonly property string currentLabel: {
        for (let i = 0; i < options.length; i++) {
            if (options[i].val === currentValue) return options[i].label;
        }
        return options.length > 0 ? options[0].label : "";
    }

    implicitWidth: ddBtn.implicitWidth
    implicitHeight: 28
    z: open ? 80 : 1

    Rectangle {
        id: ddBtn
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        height: 28
        implicitWidth: ddRow.implicitWidth + 18
        width: implicitWidth
        radius: 14
        color: (ddM.containsMouse || dd.open) ? Theme.surfaceContainerHighest : Theme.surfaceContainer
        border.width: 1
        border.color: dd.open ? Theme.primary : Theme.glassBorder
        opacity: dd.disabled ? 0.45 : 1.0
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        RowLayout {
            id: ddRow
            anchors.centerIn: parent
            spacing: 5
            Text {
                text: dd.currentLabel
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
            Text {
                text: dd.open ? "󰅃" : "󰅀"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 11
            }
        }

        MouseArea {
            id: ddM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: dd.open = !dd.open
        }
    }

    // Expanded dropdown menu
    Rectangle {
        id: ddMenu
        visible: opacity > 0.01
        anchors.right: parent.right
        anchors.top: ddBtn.bottom
        anchors.topMargin: 4
        width: Math.max(ddBtn.width, ddCol.implicitWidth + 12)
        height: ddCol.implicitHeight + 10
        radius: 14
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder
        z: 90

        opacity: dd.open ? 1.0 : 0.0
        scale: dd.open ? 1.0 : 0.92
        transformOrigin: Item.TopRight
        Behavior on opacity { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

        ColumnLayout {
            id: ddCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 5
            spacing: 2

            Repeater {
                model: dd.options

                delegate: Rectangle {
                    required property var modelData
                    readonly property bool isSel: modelData.val === dd.currentValue
                    Layout.fillWidth: true
                    Layout.preferredHeight: 28
                    radius: 9
                    color: isSel
                        ? Theme.primaryContainer
                        : (optM.containsMouse ? Theme.surfaceContainerHighest : "transparent")
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.leftMargin: 10
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        text: modelData.label
                        color: isSel ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: isSel ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        id: optM
                        anchors.fill: parent
                        enabled: dd.open
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            dd.open = false;
                            dd.picked(modelData.val);
                        }
                    }
                }
            }
        }
    }
}
