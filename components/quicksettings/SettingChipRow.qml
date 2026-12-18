import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

RowLayout {
    property string label: ""
    property var options: []
    property var currentValue: null
    property color activeColor: Theme.primary
    property color activeFgColor: Theme.fgPrimary
    property bool allowCustom: false
    property int customFactor: 1
    property string customSuffix: ""
    property int customMin: 1
    property int customMax: 999
    signal picked(var val)

    Layout.fillWidth: true
    spacing: 4

    Text {
        text: label
        Layout.preferredWidth: 46
        color: Theme.fgSurfaceVariant
        font.family: Theme.fontSans
        font.pixelSize: 10
        font.weight: Font.Medium
    }

    Repeater {
        model: options
        delegate: Rectangle {
            required property var modelData
            readonly property bool sel: currentValue === modelData.val
            Layout.fillWidth: true
            Layout.preferredHeight: 24
            radius: 12
            color: sel ? activeColor : Theme.surfaceContainerHighest
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                anchors.centerIn: parent
                text: modelData.label
                color: sel ? activeFgColor : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: sel ? Font.DemiBold : Font.Medium
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: picked(modelData.val)
            }
        }
    }

    // Optional manual numeric input pill
    Rectangle {
        visible: allowCustom
        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
        color: customEdit.activeFocus ? Theme.surfaceContainerHighest : Theme.surfaceContainer
        border.width: customEdit.activeFocus ? 1.5 : 1
        border.color: customEdit.activeFocus ? activeColor : Theme.glassBorder

        Row {
            anchors.centerIn: parent
            spacing: 1
            TextInput {
                id: customEdit
                width: 24
                horizontalAlignment: TextInput.AlignRight
                text: currentValue > 0 ? String(Math.round(currentValue / customFactor)) : ""
                color: Theme.fgSurface
                font.family: Theme.fontMono
                font.pixelSize: 10
                font.weight: Font.DemiBold
                maximumLength: 3
                selectByMouse: true
                validator: IntValidator { bottom: customMin; top: customMax }
                onEditingFinished: {
                    const n = parseInt(text, 10);
                    if (!isNaN(n) && n >= customMin && n <= customMax) {
                        picked(n * customFactor);
                    }
                }
                Keys.onReturnPressed: { focus = false; editingFinished(); }
            }
            Text {
                visible: customSuffix.length > 0
                text: customSuffix
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 10
            }
        }
    }
}
