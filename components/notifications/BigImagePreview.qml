import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import "../../theme"

ClippingRectangle {
    id: bigImgBox
    property string src: ""
    property bool onlyIfLarge: false

    readonly property bool isLoaded: previewImg.status === Image.Ready
    readonly property bool qualifies: !onlyIfLarge || previewImg.implicitWidth >= 100 || previewImg.implicitHeight >= 100
    readonly property real aspect: (previewImg.implicitWidth > 0 && previewImg.implicitHeight > 0)
        ? (previewImg.implicitHeight / previewImg.implicitWidth)
        : 0.56

    visible: src.length > 0 && isLoaded && qualifies
    Layout.fillWidth: true
    Layout.preferredHeight: visible ? Math.max(88, Math.min(168, Math.round(width * aspect))) : 0
    Layout.topMargin: visible ? 6 : 0
    radius: 14
    color: Theme.surfaceContainerHighest

    Image {
        id: previewImg
        anchors.fill: parent
        source: bigImgBox.src
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        smooth: true
        mipmap: true
    }
}
