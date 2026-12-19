import QtQuick
import QtQuick.Effects

// Drop-in rounded-corner clipping container (replaces Quickshell ClippingRectangle using public Qt6 Effects)
Item {
    id: root

    property real radius: 0
    property color color: "transparent"
    property bool contentUnderBorder: false
    property alias border: borderRect.border
    default property alias contentData: inner.data

    // Background + child content clipped to rounded rect mask
    Item {
        id: contentHost
        anchors.fill: parent
        visible: !root.useMask

        Rectangle {
            anchors.fill: parent
            radius: root.radius
            color: root.color
            clip: true
        }
    }

    readonly property bool useMask: root.radius > 0 && inner.children.length > 0

    Item {
        id: inner
        anchors.fill: parent
        visible: !root.useMask
        layer.enabled: root.useMask
        layer.smooth: true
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

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: root.color
        visible: root.useMask
    }

    MultiEffect {
        anchors.fill: parent
        visible: root.useMask
        source: inner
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
