import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal openPicker()

    readonly property var wp: Core.wallpaper || ({})
    readonly property var cfg: Core.config || ({})
    readonly property string currentPath: String(wp.current || "")
    readonly property bool hasAwww: Boolean(wp.hasAwww)
    readonly property bool useAwww: Boolean(wp.useAwww)
    readonly property bool autoRotate: Boolean(wp.autoRotate)
    readonly property string rotateOrder: String(cfg.rotateOrder || "random")
    readonly property int rotateIntervalSec: Number(cfg.rotateIntervalSec || 300)

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        property bool enabledPill: true
        signal toggled()
        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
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
        Layout.fillWidth: true
        radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1
        border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 12
        }
    }

    ColumnLayout {
        spacing: 2
        Text {
            text: "Wallpapers"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Background rendering, directory, and automatic rotation"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    InstallDepBanner {
        visible: !root.hasAwww
        message: "Install `awww` for animated wallpapers and smooth transitions."
        packages: ["awww"]
    }

    // Current wallpaper preview
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 14

            ClippingRect {
                Layout.preferredWidth: 160
                Layout.preferredHeight: 92
                radius: 12
                color: Theme.surfaceContainerHigh

                Image {
                    anchors.fill: parent
                    visible: root.currentPath.length > 0
                    source: root.currentPath.length > 0 ? ("file://" + root.currentPath) : ""
                    sourceSize: Qt.size(320, 184)
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                    cache: false
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: root.currentPath.length > 0
                        ? root.currentPath.slice(root.currentPath.lastIndexOf("/") + 1)
                        : "No wallpaper selected"
                    elide: Text.ElideMiddle
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }

                RowLayout {
                    spacing: 8
                    Rectangle {
                        Layout.preferredHeight: 30
                        Layout.preferredWidth: pickTxt.implicitWidth + 22
                        radius: 15
                        color: pickM.containsMouse ? Theme.primary : Theme.primaryContainer
                        Text {
                            id: pickTxt
                            anchors.centerIn: parent
                            text: "Open picker"
                            color: pickM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: pickM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.openPicker()
                        }
                    }

                    Rectangle {
                        Layout.preferredHeight: 30
                        Layout.preferredWidth: rndTxt.implicitWidth + 18
                        radius: 15
                        color: rndM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                        Text {
                            id: rndTxt
                            anchors.centerIn: parent
                            text: "Shuffle"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.Medium
                        }
                        MouseArea {
                            id: rndM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Core.dispatch("wallpaper.random", {})
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Animated mode (awww)"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: root.hasAwww
                        ? "Use awww-daemon for transitions and animated GIFs"
                        : "awww binary not found in PATH"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                enabledPill: root.hasAwww
                checked: root.hasAwww && root.useAwww
                onToggled: Core.dispatch("wallpaper.toggleAwww", {})
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Auto-rotate wallpapers"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Cycle every " + Math.round(root.rotateIntervalSec / 60) + " min (" + root.rotateOrder + ")"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.autoRotate
                onToggled: Core.dispatch("wallpaper.toggleAutoRotate", {})
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: "Rotation order"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
            Item { Layout.fillWidth: true }
            Repeater {
                model: ["random", "alphabetical"]
                delegate: Rectangle {
                    required property string modelData
                    readonly property bool sel: root.rotateOrder === modelData
                    Layout.preferredHeight: 28
                    Layout.preferredWidth: ordTxt.implicitWidth + 20
                    radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text {
                        id: ordTxt
                        anchors.centerIn: parent
                        text: modelData === "random" ? "Random" : "Alphabetical"
                        color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: sel ? Font.DemiBold : Font.Medium
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("config.set", { rotateOrder: modelData })
                    }
                }
            }
        }
    }
}
