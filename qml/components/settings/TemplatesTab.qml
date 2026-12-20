import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal openWallpapers()

    readonly property var deps: Core.deps || ({})
    readonly property bool hasMatugen: Boolean(deps.matugen)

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
        Text { text: "Themes & Templates"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 22; font.weight: Font.DemiBold }
        Text { text: "Material 3 palette generation powered by matugen"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
    }

    InstallDepBanner {
        visible: !root.hasMatugen
        message: "Install `matugen` to generate Material 3 palettes from your wallpaper."
        packages: ["matugen"]
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Rectangle { width: 8; height: 8; radius: 4; color: root.hasMatugen ? "#52D874" : Theme.error }
            ColumnLayout {
                spacing: 1
                Text { text: "matugen"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 13; font.weight: Font.DemiBold }
                Text {
                    text: root.hasMatugen
                        ? ("Installed · Active scheme: " + String((Core.config && Core.config.colorScheme) || "scheme-vibrant"))
                        : "Missing · Install matugen for automatic wallpaper-based theming"
                    color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 30; Layout.preferredWidth: genTxt.implicitWidth + 20; radius: 15
                color: genM.containsMouse ? Theme.primary : Theme.primaryContainer
                opacity: root.hasMatugen ? 1.0 : 0.45
                Text { id: genTxt; anchors.centerIn: parent; text: "Regenerate"; color: genM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                MouseArea { id: genM; anchors.fill: parent; enabled: root.hasMatugen; hoverEnabled: true; cursorShape: root.hasMatugen ? Qt.PointingHandCursor : Qt.ArrowCursor; onClicked: Core.dispatch("theme.regenerate", {}) }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text { text: "Pick a wallpaper"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.Medium }
                Text { text: "Changing wallpaper automatically updates your shell palette"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 30; Layout.preferredWidth: opTxt.implicitWidth + 20; radius: 15
                color: opM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text { id: opTxt; anchors.centerIn: parent; text: "Open picker"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.Medium }
                MouseArea { id: opM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.openWallpapers() }
            }
        }
    }
}
