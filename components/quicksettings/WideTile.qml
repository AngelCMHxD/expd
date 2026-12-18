import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Rectangle {
    id: wtile
    property string icon: ""
    property string label: ""
    property string sublabel: ""
    property bool active: false
    property bool squishBoost: false
    property real expandAmt: (wm.pressed || squishBoost) ? 1.0 : 0.0
    signal clicked()

    Behavior on expandAmt {
        SpringAnimation { spring: 16.0; damping: 0.52; epsilon: 0.002 }
    }

    Timer {
        id: wtileImpulse
        interval: 45
        onTriggered: wtile.squishBoost = false
    }

    height: 58
    radius: active ? 18 : 29
    color: active
        ? Theme.primary
        : (wm.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)

    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 14
        spacing: 11

        Text {
            text: wtile.icon
            color: wtile.active ? Theme.fgPrimary : Theme.fgSurface
            font.family: Theme.fontMono
            font.pixelSize: 18
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 0

            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: wtile.label
                color: wtile.active ? Theme.fgPrimary : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }

            Text {
                Layout.fillWidth: true
                visible: wtile.sublabel.length > 0
                elide: Text.ElideRight
                text: wtile.sublabel
                color: wtile.active ? Theme.alpha(Theme.fgPrimary, 0.78) : Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
            }
        }
    }

    MouseArea {
        id: wm
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            wtile.squishBoost = true;
            wtileImpulse.restart();
            wtile.clicked();
        }
    }
}
