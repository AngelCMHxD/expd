import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

// Android 17 / M3E SplitTile with matching GTK4 VectorIcon & chevron
Rectangle {
    id: stile
    property string iconName: ""
    property bool iconEnabled: true
    property bool iconConnected: false
    property int iconStrength: 100
    property bool iconPowered: true
    property real iconVolume: 0.5
    property bool iconMuted: false

    property string label: ""
    property string sublabel: ""
    property bool active: false
    property bool squishBoost: false
    signal toggleClicked()
    signal menuClicked()

    Timer {
        id: stileImpulse
        interval: 45
        onTriggered: stile.squishBoost = false
    }

    function triggerSquish() {
        squishBoost = true;
        stileImpulse.restart();
    }

    height: 62
    radius: active ? 20 : 31
    scale: (bodyMouse.pressed || iconMouse.pressed || squishBoost) ? 0.97 : 1.0
    color: active
        ? (bodyMouse.containsMouse ? Theme.alpha(Theme.primaryContainer, 0.95) : Theme.primaryContainer)
        : (bodyMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)

    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    MouseArea {
        id: bodyMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onEntered: Core.playSound("hover", 0)
        onClicked: {
            stile.triggerSquish();
            Core.playSound("tileClick", 0);
            stile.menuClicked();
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 9
        anchors.rightMargin: 12
        spacing: 10

        Rectangle {
            id: iconCircle
            Layout.preferredWidth: 44
            Layout.preferredHeight: 44
            radius: stile.active ? 12 : 22
            color: stile.active
                ? (iconMouse.containsMouse ? Theme.primary : Theme.alpha(Theme.primary, 0.24))
                : (iconMouse.containsMouse ? Theme.outlineVariant : Theme.surfaceContainerHighest)

            scale: iconMouse.pressed ? 0.90 : (iconMouse.containsMouse ? 1.05 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            VectorIcon {
                anchors.centerIn: parent
                name: stile.iconName
                iconSize: 19
                color: stile.active
                    ? (iconMouse.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer)
                    : Theme.fgSurface
                accentColor: stile.active
                    ? (iconMouse.containsMouse ? Theme.fgPrimary : Theme.primary)
                    : Theme.primary
                errorColor: color
                stateEnabled: stile.iconEnabled
                stateConnected: stile.iconConnected
                stateStrength: stile.iconStrength
                statePowered: stile.iconPowered
                stateVolume: stile.iconVolume
                stateMuted: stile.iconMuted
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }

            MouseArea {
                id: iconMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onEntered: Core.playSound("hover", 0)
                onClicked: {
                    const nextOn = !stile.active;
                    stile.triggerSquish();
                    stile.toggleClicked();
                    Core.playSound("toggleSwitch", nextOn ? 1.0 : 0.0);
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            spacing: 1

            Text {
                Layout.fillWidth: true
                text: stile.label
                elide: Text.ElideRight
                color: stile.active ? Theme.fgPrimaryContainer : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }

            Text {
                Layout.fillWidth: true
                visible: stile.sublabel.length > 0
                text: stile.sublabel
                elide: Text.ElideRight
                color: stile.active
                    ? Theme.alpha(Theme.fgPrimaryContainer, 0.78)
                    : Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
            }
        }

        VectorIcon {
            name: "chevronRight"
            iconSize: 13
            color: stile.active
                ? Theme.alpha(Theme.fgPrimaryContainer, 0.72)
                : Theme.fgSurfaceVariant
        }
    }
}
