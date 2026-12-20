import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property var deps: Core.deps || ({})
    readonly property bool hasBackend: Boolean(deps.hyprsunset) || Boolean(deps.wlsunset)
    readonly property string backendName: deps.hyprsunset ? "hyprsunset" : (deps.wlsunset ? "wlsunset" : "none")
    readonly property bool enabledVal: Boolean(cfg.nightLightEnabled)
    readonly property int tempK: Number(cfg.nightLightTemp || 4000)

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        property bool enabledPill: true
        signal toggled()
        Layout.preferredWidth: 46; Layout.preferredHeight: 26; radius: 13
        opacity: enabledPill ? 1.0 : 0.45
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Rectangle {
            width: 20; height: 20; radius: 10; y: 3
            x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
        }
        MouseArea {
            anchors.fill: parent
            enabled: tp.enabledPill
            cursorShape: tp.enabledPill ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: tp.toggled()
        }
    }

    component SettingCard: Rectangle {
        default property alias body: col.data
        Layout.fillWidth: true; radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1; border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        ColumnLayout { id: col; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 14; spacing: 12 }
    }

    ColumnLayout {
        spacing: 2
        Text { text: "Night Light"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 22; font.weight: Font.DemiBold }
        Text { text: "Warm color temperature filter for reduced eye strain"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
    }

    // v1-style dependency install banner when neither hyprsunset nor wlsunset is installed
    InstallDepBanner {
        visible: !root.hasBackend
        message: "Install `wlsunset` or `hyprsunset` to enable Night Light."
        packages: ["wlsunset"]
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text { text: "Enable Night Light"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: root.hasBackend ? ("Backend: " + root.backendName) : "No backend installed"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                enabledPill: root.hasBackend
                checked: root.hasBackend && root.enabledVal
                onToggled: Core.dispatch("nightlight.apply", { enabled: !root.enabledVal, temp: root.tempK })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "Color temperature"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Text { text: root.tempK + " K"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 12; font.weight: Font.DemiBold }
        }

        Slider {
            Layout.fillWidth: true
            enabled: root.hasBackend
            from: 2000
            to: 6500
            stepSize: 100
            value: root.tempK
            onMoved: Core.dispatch("nightlight.apply", { enabled: root.enabledVal, temp: Math.round(value) })
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text { text: "Presets"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [2700, 3500, 4500, 5500]
                delegate: Rectangle {
                    required property int modelData
                    readonly property bool sel: root.tempK === modelData
                    Layout.preferredHeight: 28; Layout.preferredWidth: pTxt.implicitWidth + 18; radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    opacity: root.hasBackend ? 1.0 : 0.45
                    Text { id: pTxt; anchors.centerIn: parent; text: modelData + "K"; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea {
                        anchors.fill: parent; enabled: root.hasBackend; cursorShape: root.hasBackend ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: Core.dispatch("nightlight.apply", { enabled: root.enabledVal, temp: modelData })
                    }
                }
            }
        }
    }
}
