import QtQuick
import QtQuick.Layouts
import "../../theme"

Rectangle {
    id: cardRoot
    required property var view
    default property alias cardContent: innerCol.data
    property string title: ""
    property string keywords: ""
    property bool baseVisible: true
    readonly property bool isUmbrielCard: true
    readonly property bool titleMatches: cardRoot.view.searching && cardRoot.view.matchesSearch((title || "") + " " + (keywords || ""))
    readonly property bool searchMatch: {
        const _q = cardRoot.view.normalizedQuery;
        const _c = cardRoot.view.cfgData;
        if (!cardRoot.view.searching) return true;
        return titleMatches || cardRoot.view.matchesSearch((title || "") + " " + (keywords || "") + " " + cardRoot.view.collectSearchText(innerCol));
    }
    readonly property bool shown: baseVisible && searchMatch
    readonly property real fullHeight: innerCol.implicitHeight + 16
    property real animHeight: shown ? fullHeight : 0
    property real animMargin: shown ? 10 : 0

    visible: opacity > 0.01 || animHeight > 0.5 || animMargin > 0.5
    opacity: shown ? 1.0 : 0.0
    scale: shown ? 1.0 : 0.96
    transformOrigin: Item.Top
    transform: Translate {
        y: cardRoot.shown ? 0 : -6
        Behavior on y {
            enabled: cardRoot.view.animateSearch
            NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
        }
    }
    clip: opacity < 0.99 || animHeight < (fullHeight - 1)
    Layout.fillWidth: true
    Layout.minimumHeight: 0
    Layout.preferredHeight: animHeight
    Layout.maximumHeight: animHeight
    Layout.bottomMargin: animMargin
    radius: Theme.radiusMedium
    color: Theme.alpha(Theme.surfaceContainerLow, 0.72)
    border.width: 1
    border.color: Theme.glassBorder
    implicitHeight: animHeight

    Behavior on opacity {
        enabled: cardRoot.view.animateSearch
        NumberAnimation { duration: 160; easing.type: Easing.OutCubic }
    }
    Behavior on scale {
        enabled: cardRoot.view.animateSearch
        NumberAnimation { duration: 200; easing.type: Easing.OutCubic }
    }
    Behavior on animHeight {
        enabled: cardRoot.view.animateSearch
        NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
    }
    Behavior on animMargin {
        enabled: cardRoot.view.animateSearch
        NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
    }

    ColumnLayout {
        id: innerCol
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        anchors.topMargin: 12
        spacing: 0

        Text {
            visible: title.length > 0
            text: title
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
            Layout.bottomMargin: 8
        }
    }
}
