import QtQuick
import QtQuick.Effects

// Drop-in rounded-corner clipping container using public Qt6 Effects.
// Keeps `inner` visible: true and uses ShaderEffectSource { hideSource: true }
// so interactive children (MouseArea, Flickable, TextInput) keep receiving input!
Item {
    id: root

    property real radius: 0
    property color color: "transparent"
    property bool contentUnderBorder: false
    property alias border: borderRect.border
    default property alias contentData: inner.data

    readonly property bool useMask: root.radius > 0 && inner.children.length > 0

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: root.color
        clip: !root.useMask
    }

    Item {
        id: inner
        anchors.fill: parent
    }

    ShaderEffectSource {
        id: innerSrc
        sourceItem: root.useMask ? inner : null
        hideSource: root.useMask
        live: true
        smooth: true
        visible: false
    }

    Rectangle {
        id: maskShape
        anchors.fill: parent
        radius: root.radius
        color: "#ffffff"
        visible: false
        layer.enabled: root.useMask
        layer.smooth: true
    }

    MultiEffect {
        anchors.fill: parent
        visible: root.useMask
        source: innerSrc
        maskEnabled: true
        maskSource: maskShape
        maskThresholdMin: 0.5
        maskSpreadAtMin: 1.0
    }

    Rectangle {
        id: borderRect
        anchors.fill: parent
        radius: root.radius
        color: "transparent"
        z: root.contentUnderBorder ? 10 : -1
    }
}
