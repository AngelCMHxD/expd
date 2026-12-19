import QtQuick
import QtQuick.Layouts
import "../../theme"

Rectangle {
    id: stepRoot
    property var view: (parent && parent.parent && parent.parent.isUmbrielCard) ? parent.parent.view : null
    property string label: ""
    property string keywords: ""
    property real value: 0
    property real step: 1
    property real minVal: 0
    property real maxVal: 100
    property string suffix: ""
    property int decimals: 0
    signal valueChangedRequest(real nextVal)
    readonly property bool searchHit: Boolean(stepRoot.view && stepRoot.view.searching && stepRoot.view.matchesSearch(label + " " + keywords))
    readonly property bool cardTitleMatches: parent && parent.parent && parent.parent.isUmbrielCard ? parent.parent.titleMatches : false
    readonly property bool rowShown: !(stepRoot.view && stepRoot.view.searching) || searchHit || cardTitleMatches
    property real rowAnimHeight: rowShown ? 40 : 0
    property real rowAnimMargin: rowShown ? 8 : 0

    visible: opacity > 0.01 || rowAnimHeight > 0.5 || rowAnimMargin > 0.5
    opacity: rowShown ? 1.0 : 0.0
    clip: opacity < 0.99 || rowAnimHeight < 39
    onValueChanged: valPopAnim.restart()

    Layout.fillWidth: true
    Layout.minimumHeight: 0
    Layout.preferredHeight: rowAnimHeight
    Layout.maximumHeight: rowAnimHeight
    Layout.bottomMargin: rowAnimMargin
    implicitHeight: rowAnimHeight
    Behavior on opacity { enabled: (stepRoot.view ? stepRoot.view.animateSearch : false); NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
    Behavior on rowAnimHeight { enabled: (stepRoot.view ? stepRoot.view.animateSearch : false); NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
    Behavior on rowAnimMargin { enabled: (stepRoot.view ? stepRoot.view.animateSearch : false); NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
    radius: 12
    color: Theme.surfaceContainerHigh
    border.width: 1
    border.color: searchHit ? Theme.alpha(Theme.primary, 0.65) : "transparent"
    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 8
        spacing: 8

        Text {
            Layout.fillWidth: true
            text: label
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 12
            font.weight: Font.Medium
            elide: Text.ElideRight
        }

        Rectangle {
            width: 26
            height: 26
            radius: 13
            color: minusM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            scale: minusM.pressed ? 0.86 : (minusM.containsMouse ? 1.06 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Text { anchors.centerIn: parent; text: "−"; color: Theme.fgSurface; font.pixelSize: 14; font.weight: Font.Bold }
            MouseArea {
                id: minusM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    const next = Math.max(minVal, Number((value - step).toFixed(decimals)));
                    if (next !== value) valueChangedRequest(next);
                }
            }
        }

        Text {
            id: stepValTxt
            Layout.minimumWidth: 52
            horizontalAlignment: Text.AlignHCenter
            text: value.toFixed(decimals) + suffix
            color: Theme.primary
            font.family: Theme.fontMono
            font.pixelSize: 12
            font.weight: Font.Bold

            SequentialAnimation on scale {
                id: valPopAnim
                running: false
                NumberAnimation { to: 1.18; duration: 75; easing.type: Easing.OutQuad }
                SpringAnimation { to: 1.0; spring: Motion.spatialSpring; damping: Motion.spatialDamping }
            }
        }

        Rectangle {
            width: 26
            height: 26
            radius: 13
            color: plusM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            scale: plusM.pressed ? 0.86 : (plusM.containsMouse ? 1.06 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Text { anchors.centerIn: parent; text: "+"; color: Theme.fgSurface; font.pixelSize: 14; font.weight: Font.Bold }
            MouseArea {
                id: plusM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    const next = Math.min(maxVal, Number((value + step).toFixed(decimals)));
                    if (next !== value) valueChangedRequest(next);
                }
            }
        }
    }
}
