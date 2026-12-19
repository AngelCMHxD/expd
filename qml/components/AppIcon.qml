import QtQuick
import "../theme"

Item {
    id: root

    property string appId: ""
    property string source: ""
    property string fallbackName: ""
    property string glyph: ""
    property bool useMonoGlyph: false
    property bool selected: false
    property real badgeRadius: Math.max(4, Math.round(Math.min(width, height) * 0.3))
    property int fontPixelSize: Math.max(9, Math.round(Math.min(width, height) * (useMonoGlyph ? 0.5 : 0.46)))

    readonly property string effectiveSource: root.source.length > 0
        ? root.source
        : (root.appId.length > 0 ? ("image://expressive/app/" + encodeURIComponent(root.appId)) : "")

    readonly property bool showBadge: root.effectiveSource.length === 0
        || iconImg.status === Image.Error
        || (iconImg.status === Image.Ready && (iconImg.implicitWidth <= 0 || iconImg.implicitHeight <= 0))

    Image {
        id: iconImg
        anchors.fill: parent
        visible: root.effectiveSource.length > 0 && !root.showBadge
        sourceSize.width: Math.max(16, Math.round(root.width * 2))
        sourceSize.height: Math.max(16, Math.round(root.height * 2))
        smooth: true
        mipmap: true
        asynchronous: true
        source: root.effectiveSource
    }

    Rectangle {
        anchors.fill: parent
        visible: root.showBadge
        radius: root.badgeRadius
        color: root.selected ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Text {
            anchors.centerIn: parent
            text: root.glyph.length > 0 ? root.glyph : Theme.initialForName(root.fallbackName || root.appId)
            color: root.selected ? Theme.fgPrimary : Theme.primary
            font.family: root.useMonoGlyph ? Theme.fontMono : Theme.fontSans
            font.pixelSize: root.fontPixelSize
            font.weight: root.useMonoGlyph ? Font.Normal : Font.Bold
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }
    }
}
