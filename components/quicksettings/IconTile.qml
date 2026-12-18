import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Rectangle {
    id: itile
    property string icon: ""
    property string tooltip: ""
    property bool active: false
    property bool squishBoost: false
    property real expandAmt: (im.pressed || squishBoost) ? 1.0 : 0.0
    signal clicked()

    Behavior on expandAmt {
        SpringAnimation { spring: 16.0; damping: 0.52; epsilon: 0.002 }
    }

    Timer {
        id: itileImpulse
        interval: 45
        onTriggered: itile.squishBoost = false
    }

    height: 58
    // Exact Android 17 M3E morph: circle (29) inactive -> rounded squircle (18) active
    radius: active ? 18 : 29
    color: active
        ? Theme.primary
        : (im.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)

    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    Text {
        anchors.centerIn: parent
        text: itile.icon
        color: itile.active ? Theme.fgPrimary : Theme.fgSurface
        font.family: Theme.fontMono
        font.pixelSize: 20
        Behavior on color { ColorAnimation { duration: Motion.fast } }
    }

    MouseArea {
        id: im
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            itile.squishBoost = true;
            itileImpulse.restart();
            itile.clicked();
        }
    }
}
