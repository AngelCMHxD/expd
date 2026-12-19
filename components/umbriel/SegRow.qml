import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: segRoot
    property var view: (parent && parent.parent && parent.parent.isUmbrielCard) ? parent.parent.view : null
    property string label: ""
    property string keywords: ""
    property var options: []
    property string currentValue: ""
    signal selected(string val)
    readonly property string optionsText: {
        const list = options || [];
        const parts = [];
        for (let i = 0; i < list.length; i++) {
            const o = list[i];
            if (typeof o === "string") parts.push(o);
            else if (o && o.label) parts.push(o.label);
        }
        return parts.join(" ");
    }
    readonly property bool searchHit: Boolean(segRoot.view && segRoot.view.searching && segRoot.view.matchesSearch(label + " " + keywords + " " + optionsText))
    readonly property bool cardTitleMatches: parent && parent.parent && parent.parent.isUmbrielCard ? parent.parent.titleMatches : false
    readonly property bool rowShown: !(segRoot.view && segRoot.view.searching) || searchHit || cardTitleMatches
    readonly property real rowFullHeight: (label.length > 0 ? (segLabel.implicitHeight + 5) : 0) + segContainer.implicitHeight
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
    spacing: 5
    Behavior on opacity { enabled: (segRoot.view ? segRoot.view.animateSearch : false); NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
    Behavior on rowAnimHeight { enabled: (segRoot.view ? segRoot.view.animateSearch : false); NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
    Behavior on rowAnimMargin { enabled: (segRoot.view ? segRoot.view.animateSearch : false); NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

    Text {
        id: segLabel
        visible: label.length > 0
        text: label
        color: ((segRoot.view && segRoot.view.searching) && segRoot.view.matchesSearch(label)) ? Theme.primary : Theme.fgSurfaceVariant
        font.family: Theme.fontSans
        font.pixelSize: 11
        font.weight: Font.Medium
    }

    Item {
        id: segContainer
        Layout.fillWidth: true
        implicitHeight: segFlow.implicitHeight

        readonly property int activeIndex: {
            const list = segRoot.options || [];
            for (let i = 0; i < list.length; i++) {
                const id = typeof list[i] === "string" ? list[i] : list[i].id;
                if (id === segRoot.currentValue) return i;
            }
            return -1;
        }
        readonly property var activeItem: (activeIndex >= 0 && segRep.count > activeIndex && segFlow.width > 0)
            ? segRep.itemAt(activeIndex)
            : null

        // Gliding active highlight pill (handles multi-line Flow wrapping smoothly)
        Rectangle {
            id: segHighlight
            visible: segContainer.activeItem !== null
            x: segContainer.activeItem ? segContainer.activeItem.x : 0
            y: segContainer.activeItem ? segContainer.activeItem.y : 0
            width: segContainer.activeItem ? segContainer.activeItem.width : 0
            height: segContainer.activeItem ? segContainer.activeItem.height : 28
            radius: 14
            color: Theme.primaryContainer

            Behavior on x { enabled: (segRoot.view ? segRoot.view.visible : false) && width > 0; SpringAnimation { spring: 10.5; damping: 0.70; epsilon: 0.4 } }
            Behavior on y { enabled: (segRoot.view ? segRoot.view.visible : false) && width > 0; SpringAnimation { spring: 10.5; damping: 0.70; epsilon: 0.4 } }
            Behavior on width { enabled: (segRoot.view ? segRoot.view.visible : false) && width > 0; SpringAnimation { spring: 10.5; damping: 0.70; epsilon: 0.4 } }
        }

        Flow {
            id: segFlow
            width: parent.width
            spacing: 6

            Repeater {
                id: segRep
                model: segRoot.options
                delegate: Rectangle {
                    required property var modelData
                    readonly property string optId: typeof modelData === "string" ? modelData : modelData.id
                    readonly property string optLabel: typeof modelData === "string" ? modelData : modelData.label
                    readonly property bool active: segRoot.currentValue === optId

                    implicitWidth: segTxt.implicitWidth + 18
                    height: 28
                    radius: 14
                    color: active ? "transparent" : (segM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    scale: segM.pressed ? 0.93 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    Text {
                        id: segTxt
                        anchors.centerIn: parent
                        text: optLabel
                        color: active ? Theme.fgPrimaryContainer : Theme.fgSurface
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: active ? Font.DemiBold : Font.Normal
                    }

                    MouseArea {
                        id: segM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: segRoot.selected(optId)
                    }
                }
            }
        }
    }
}
