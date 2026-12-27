import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

// Android 17 / M3E WideTile with matching GTK4 VectorIcon
Rectangle {
    id: wtile
    property string iconName: ""
    property bool iconMuted: false
    property bool iconDnd: false
    property bool iconDark: true
    property string iconMode: "balanced"

    property string label: ""
    property string sublabel: ""
    property bool active: false
    property bool squishBoost: false
    signal clicked()

    Timer {
        id: wtileImpulse
        interval: 45
        onTriggered: wtile.squishBoost = false
    }

    height: 58
    radius: active ? 18 : 29
    scale: (wm.pressed || squishBoost) ? 0.96 : 1.0
    color: active
        ? Theme.primary
        : (wm.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)

    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 14
        spacing: 11

        VectorIcon {
            name: wtile.iconName
            iconSize: 18
            color: wtile.active ? Theme.fgPrimary : Theme.fgSurface
            accentColor: wtile.active ? Theme.fgPrimary : Theme.primary
            errorColor: color
            stateMuted: wtile.iconMuted
            stateDnd: wtile.iconDnd
            stateDark: wtile.iconDark
            stateMode: wtile.iconMode
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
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
        onEntered: Core.playSound("hover", 0)
        onClicked: {
            const nextOn = !wtile.active;
            wtile.squishBoost = true;
            wtileImpulse.restart();
            wtile.clicked();
            Core.playSound("toggleSwitch", nextOn ? 1.0 : 0.0);
        }
    }
}
