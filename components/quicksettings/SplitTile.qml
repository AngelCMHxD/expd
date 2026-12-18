import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Rectangle {
    id: stile
    property string icon: ""
    property string label: ""
    property string sublabel: ""
    property bool active: false
    property bool squishBoost: false
    property real expandAmt: (bodyMouse.pressed || iconMouse.pressed || squishBoost) ? 1.0 : 0.0
    signal toggleClicked()
    signal menuClicked()

    Behavior on expandAmt {
        SpringAnimation { spring: 16.0; damping: 0.52; epsilon: 0.002 }
    }

    Timer {
        id: stileImpulse
        interval: 45
        onTriggered: stile.squishBoost = false
    }

    function triggerSquish() {
        squishBoost = true;
        stileImpulse.restart();
    }

    height: 64
    // Android 17 M3E: full pill when inactive, expressive rounded-rect when active
    radius: active ? 20 : 32
    color: active
        ? (bodyMouse.containsMouse ? Theme.alpha(Theme.primaryContainer, 0.95) : Theme.primaryContainer)
        : (bodyMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)

    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }

    // Body click opens configuration sub-menu
    MouseArea {
        id: bodyMouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: {
            stile.triggerSquish();
            stile.menuClicked();
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 9
        anchors.rightMargin: 12
        spacing: 10

        // Left toggle button (morphs concentrically with outer tile: circle inactive -> rounded squircle active)
        Rectangle {
            id: iconCircle
            Layout.preferredWidth: 46
            Layout.preferredHeight: 46
            radius: stile.active ? 12 : 23
            color: stile.active
                ? (iconMouse.containsMouse ? Theme.primary : Theme.alpha(Theme.primary, 0.24))
                : (iconMouse.containsMouse ? Theme.outlineVariant : Theme.surfaceContainerHighest)

            scale: iconMouse.pressed ? 0.90 : (iconMouse.containsMouse ? 1.05 : 1.0)
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
            Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                anchors.centerIn: parent
                text: stile.icon
                color: stile.active
                    ? (iconMouse.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer)
                    : Theme.fgSurface
                font.family: Theme.fontMono
                font.pixelSize: 19
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }

            MouseArea {
                id: iconMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: {
                    stile.triggerSquish();
                    stile.toggleClicked();
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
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

        Text {
            text: "󰅂"
            color: stile.active
                ? Theme.alpha(Theme.fgPrimaryContainer, 0.7)
                : Theme.fgSurfaceVariant
            font.family: Theme.fontMono
            font.pixelSize: 14
        }
    }
}
