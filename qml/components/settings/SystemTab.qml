import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal openSysMon()

    readonly property var stats: Core.stats || ({})
    readonly property var sm: Core.sysmon || ({})
    readonly property var deps: Core.deps || ({})
    readonly property bool hasPkexecPacman: Boolean(deps.pkexec) && Boolean(deps.pacman)
    readonly property string installingPkg: String(deps.installing || "")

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
            spacing: 10
        }
    }

    component InfoRow: RowLayout {
        property string label: ""
        property string value: ""
        Layout.fillWidth: true
        Text {
            text: label
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
        Item { Layout.fillWidth: true }
        Text {
            text: value
            color: Theme.fgSurface
            font.family: Theme.fontMono
            font.pixelSize: 11
            font.weight: Font.Medium
        }
    }

    ColumnLayout {
        spacing: 2
        Text {
            text: "System"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Shell runtime, memory footprint, and quick diagnostics"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    SettingCard {
        Text {
            text: "Expressive Shell v2"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }
        InfoRow { label: "Memory (PSS)"; value: root.stats.pss ? (Number(root.stats.pss).toFixed(1) + " MiB") : "…" }
        InfoRow { label: "Memory (RSS)"; value: root.stats.rss ? (Number(root.stats.rss).toFixed(1) + " MiB") : "…" }
        InfoRow { label: "Mode"; value: Core.sideBySide ? "Side-by-side" : "Standalone" }
        InfoRow { label: "Config path"; value: "~/.config/expressive-shell/config.toml" }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text {
                    text: "System Monitor"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Open live CPU, GPU, memory, and network graphs in Quick Settings"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: openTxt.implicitWidth + 22
                radius: 15
                color: openM.containsMouse ? Theme.primary : Theme.primaryContainer
                Text {
                    id: openTxt
                    anchors.centerIn: parent
                    text: "Open monitor"
                    color: openM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: openM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.openSysMon()
                }
            }
        }
    }

    // Dependency status overview
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            Text {
                text: "Dependencies"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 26
                Layout.preferredWidth: rfTxt.implicitWidth + 16
                radius: 13
                color: rfM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text {
                    id: rfTxt
                    anchors.centerIn: parent
                    text: "Refresh"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: rfM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Core.dispatch("deps.refresh", {})
                }
            }
        }

        Repeater {
            model: [
                { key: "matugen", pkg: "matugen", name: "matugen", role: "Dynamic Material 3 palette" },
                { key: "awww", pkg: "awww", name: "awww", role: "Animated wallpaper transitions" },
                { key: "hyprsunset", pkg: "hyprsunset", name: "hyprsunset", role: "Night light (preferred)" },
                { key: "wlsunset", pkg: "wlsunset", name: "wlsunset", role: "Night light (fallback)" },
                { key: "grim", pkg: "grim", name: "grim", role: "Screenshot capture" },
                { key: "slurp", pkg: "slurp", name: "slurp", role: "Region selection" },
                { key: "wlCopy", pkg: "wl-clipboard", name: "wl-copy", role: "Clipboard copy" },
                { key: "wfRecorder", pkg: "wf-recorder", name: "wf-recorder", role: "Screen recording" },
                { key: "hyprpicker", pkg: "hyprpicker", name: "hyprpicker", role: "Color picker" },
                { key: "cliphist", pkg: "cliphist", name: "cliphist", role: "Clipboard history" }
            ]
            delegate: RowLayout {
                required property var modelData
                readonly property bool ok: Boolean(root.deps[modelData.key])
                readonly property bool isInst: root.installingPkg === modelData.pkg
                Layout.fillWidth: true
                spacing: 8
                Rectangle { width: 8; height: 8; radius: 4; color: ok ? "#52D874" : Theme.error }
                Text { text: modelData.name; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 11; font.weight: Font.Medium }
                Text { text: modelData.role; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
                Item { Layout.fillWidth: true }
                Text { visible: ok; text: "Installed"; color: "#52D874"; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.DemiBold }
                Rectangle {
                    visible: !ok && root.hasPkexecPacman
                    Layout.preferredHeight: 22; Layout.preferredWidth: depInstTxt.implicitWidth + 16; radius: 11
                    color: isInst ? Theme.surfaceContainerHighest : (depInstM.containsMouse ? Qt.lighter(Theme.error, 1.06) : Theme.error)
                    opacity: (root.installingPkg.length > 0 && !isInst) ? 0.5 : 1.0
                    Text {
                        id: depInstTxt
                        anchors.centerIn: parent
                        text: isInst ? "Installing…" : "Install"
                        color: isInst ? Theme.fgSurface : Theme.fgError
                        font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: depInstM
                        anchors.fill: parent; hoverEnabled: true
                        enabled: root.installingPkg.length === 0
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: Core.dispatch("deps.install", { packages: [modelData.pkg] })
                    }
                }
                Text { visible: !ok && !root.hasPkexecPacman; text: "Missing"; color: Theme.error; font.family: Theme.fontSans; font.pixelSize: 10; font.weight: Font.DemiBold }
            }
        }
    }
}
