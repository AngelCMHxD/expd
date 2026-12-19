import QtQuick
import QtQuick.Layouts
import "../../theme"

Rectangle {
    id: toggleRowRoot
    property var view: (parent && parent.parent && parent.parent.isUmbrielCard) ? parent.parent.view : null
    property string label: ""
    property string subtitle: ""
    property string keywords: ""
    property bool checked: false
    signal toggled(bool nextVal)
    readonly property bool searchHit: Boolean(toggleRowRoot.view && toggleRowRoot.view.searching && toggleRowRoot.view.matchesSearch(label + " " + subtitle + " " + keywords))
    readonly property bool cardTitleMatches: parent && parent.parent && parent.parent.isUmbrielCard ? parent.parent.titleMatches : false
    readonly property bool rowShown: !(toggleRowRoot.view && toggleRowRoot.view.searching) || searchHit || cardTitleMatches
    readonly property real rowFullHeight: subtitle.length > 0 ? 48 : 38
    property real rowAnimHeight: rowShown ? rowFullHeight : 0
    property real rowAnimMargin: rowShown ? 8 : 0

    visible: opacity > 0.01 || rowAnimHeight > 0.5 || rowAnimMargin > 0.5
    opacity: rowShown ? 1.0 : 0.0
    clip: opacity < 0.99 || rowAnimHeight < (rowFullHeight - 1)
    Layout.fillWidth: true
    Layout.minimumHeight: 0
    Layout.preferredHeight: rowAnimHeight
    Layout.maximumHeight: rowAnimHeight
    Layout.bottomMargin: rowAnimMargin
    implicitHeight: rowAnimHeight
    Behavior on opacity { enabled: (toggleRowRoot.view ? toggleRowRoot.view.animateSearch : false); NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
    Behavior on rowAnimHeight { enabled: (toggleRowRoot.view ? toggleRowRoot.view.animateSearch : false); NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
    Behavior on rowAnimMargin { enabled: (toggleRowRoot.view ? toggleRowRoot.view.animateSearch : false); NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
    radius: 12
    color: togM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
    border.width: 1
    border.color: searchHit ? Theme.alpha(Theme.primary, 0.65) : "transparent"
    scale: togM.pressed ? 0.985 : 1.0
    Behavior on color { ColorAnimation { duration: Motion.fast } }
    Behavior on border.color { ColorAnimation { duration: Motion.fast } }
    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 10
        spacing: 8

        Column {
            Layout.fillWidth: true
            spacing: 1
            Text {
                width: parent.width
                text: label
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
                elide: Text.ElideRight
            }
            Text {
                visible: subtitle.length > 0
                width: parent.width
                text: subtitle
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
                elide: Text.ElideRight
            }
        }

        Rectangle {
            Layout.preferredWidth: 42
            Layout.preferredHeight: 22
            radius: 11
            color: checked ? Theme.primary : Theme.surfaceContainerHighest
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                readonly property real targetWidth: togM.pressed ? 20 : 16
                x: checked ? (parent.width - targetWidth - 3) : 3
                width: targetWidth
                height: 16
                radius: 8
                color: checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
                Behavior on x { SpringAnimation { spring: 10.5; damping: 0.70; epsilon: 0.1 } }
                Behavior on width { SpringAnimation { spring: 10.5; damping: 0.70; epsilon: 0.1 } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }
        }
    }

    MouseArea {
        id: togM
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: toggled(!checked)
    }
}
