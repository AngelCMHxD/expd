import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property bool use24h: Boolean(cfg.use24hClock)
    readonly property bool sortByUsage: Boolean(cfg.sortByUsage)
    readonly property string fontSans: String(cfg.fontSans || "Poppins")
    readonly property string fontMono: String(cfg.fontMono || "JetBrainsMono Nerd Font")
    readonly property var fileSearchRoots: (cfg.fileSearchRoots && cfg.fileSearchRoots.length !== undefined)
        ? cfg.fileSearchRoots : ["~"]
    readonly property var fileSearchIgnores: (cfg.fileSearchIgnores && cfg.fileSearchIgnores.length !== undefined)
        ? cfg.fileSearchIgnores : []

    function addFileRoot(raw) {
        const v = String(raw || "").trim();
        if (!v) return;
        const next = fileSearchRoots.slice();
        if (next.indexOf(v) === -1) {
            next.push(v);
            Core.dispatch("config.set", { fileSearchRoots: next });
        }
    }
    function removeFileRoot(idx) {
        const next = fileSearchRoots.slice();
        next.splice(idx, 1);
        Core.dispatch("config.set", { fileSearchRoots: next });
    }
    function addFileIgnore(raw) {
        const v = String(raw || "").trim();
        if (!v) return;
        const next = fileSearchIgnores.slice();
        if (next.indexOf(v) === -1) {
            next.push(v);
            Core.dispatch("config.set", { fileSearchIgnores: next });
        }
    }
    function removeFileIgnore(idx) {
        const next = fileSearchIgnores.slice();
        next.splice(idx, 1);
        Core.dispatch("config.set", { fileSearchIgnores: next });
    }

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        signal toggled()

        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Rectangle {
            width: 20
            height: 20
            radius: 10
            y: 3
            x: tp.checked ? 23 : 3
            color: tp.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
        }

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                const next = !tp.checked;
                tp.toggled();
                Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
            }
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
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }

        ColumnLayout {
            id: col
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 14
            spacing: 12
        }
    }

    // Header
    ColumnLayout {
        spacing: 2
        Text {
            text: "General"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Clock, typography, and launcher behavior"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    // Clock & Launcher toggles
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "24-hour clock"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Show top bar time as 18:30 instead of 6:30 PM"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.use24h
                onToggled: Core.dispatch("config.set", { use24hClock: !root.use24h })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Sort launcher by usage"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Prioritize frequently opened apps above alphabetical order"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.sortByUsage
                onToggled: Core.dispatch("config.set", { sortByUsage: !root.sortByUsage })
            }
        }
    }

    // Search Everything indexing settings
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Search Everything"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }
                Text {
                    text: "Folders & drives to index (cached on disk) and folder names to ignore"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: reindexTxt.implicitWidth + 20
                radius: 14
                color: reindexM.containsMouse ? Theme.primary : Theme.primaryContainer
                Text {
                    id: reindexTxt
                    anchors.centerIn: parent
                    text: "Reindex now"
                    color: reindexM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: reindexM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        Core.dispatch("files.reindex", {});
                    }
                }
            }
        }

        // Indexed folders
        Text {
            text: "Indexed folders"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        Flow {
            Layout.fillWidth: true
            spacing: 6
            Repeater {
                model: root.fileSearchRoots
                delegate: Rectangle {
                    required property string modelData
                    required property int index
                    height: 26
                    width: rootChipRow.implicitWidth + 16
                    radius: 13
                    color: Theme.surfaceContainerHigh
                    Row {
                        id: rootChipRow
                        anchors.centerIn: parent
                        spacing: 6
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: "✕"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.removeFileRoot(index)
                            }
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 32
                radius: 16
                color: Theme.surfaceContainer
                border.width: 1
                border.color: addRootInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)
                TextInput {
                    id: addRootInput
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                    clip: true
                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        visible: addRootInput.text.length === 0
                        text: "Add path (e.g. /mnt/Data)…"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                    Keys.onReturnPressed: {
                        root.addFileRoot(addRootInput.text);
                        addRootInput.text = "";
                    }
                }
            }
            Rectangle {
                Layout.preferredHeight: 32
                Layout.preferredWidth: addRootBtnTxt.implicitWidth + 20
                radius: 16
                color: addRootBtnM.containsMouse ? Theme.primary : Theme.surfaceContainerHigh
                Text {
                    id: addRootBtnTxt
                    anchors.centerIn: parent
                    text: "Add"
                    color: addRootBtnM.containsMouse ? Theme.fgPrimary : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: addRootBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.addFileRoot(addRootInput.text);
                        addRootInput.text = "";
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        // Ignored folder names
        Text {
            text: "Ignored folder names (" + root.fileSearchIgnores.length + ")"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
            font.weight: Font.DemiBold
        }

        Flow {
            Layout.fillWidth: true
            spacing: 5
            Repeater {
                model: root.fileSearchIgnores
                delegate: Rectangle {
                    required property string modelData
                    required property int index
                    height: 24
                    width: igChipRow.implicitWidth + 14
                    radius: 12
                    color: Theme.surfaceContainer
                    Row {
                        id: igChipRow
                        anchors.centerIn: parent
                        spacing: 5
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: modelData
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: "✕"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 9
                            MouseArea {
                                anchors.fill: parent
                                anchors.margins: -4
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.removeFileIgnore(index)
                            }
                        }
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 32
                radius: 16
                color: Theme.surfaceContainer
                border.width: 1
                border.color: addIgInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)
                TextInput {
                    id: addIgInput
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                    clip: true
                    Text {
                        anchors.fill: parent
                        verticalAlignment: Text.AlignVCenter
                        visible: addIgInput.text.length === 0
                        text: "Add folder name to ignore (e.g. node_modules, $RECYCLE.BIN)…"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                    Keys.onReturnPressed: {
                        root.addFileIgnore(addIgInput.text);
                        addIgInput.text = "";
                    }
                }
            }
            Rectangle {
                Layout.preferredHeight: 32
                Layout.preferredWidth: addIgBtnTxt.implicitWidth + 20
                radius: 16
                color: addIgBtnM.containsMouse ? Theme.primary : Theme.surfaceContainerHigh
                Text {
                    id: addIgBtnTxt
                    anchors.centerIn: parent
                    text: "Add"
                    color: addIgBtnM.containsMouse ? Theme.fgPrimary : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: addIgBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.addFileIgnore(addIgInput.text);
                        addIgInput.text = "";
                    }
                }
            }
        }
    }

    // Typography
    SettingCard {
        Text {
            text: "Typography"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Text {
                Layout.preferredWidth: 96
                text: "UI font"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
            FontPicker {
                currentFont: root.fontSans
                onFontSelected: family => Core.dispatch("config.set", { fontSans: family })
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Text {
                Layout.preferredWidth: 96
                text: "Mono font"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
            }
            FontPicker {
                currentFont: root.fontMono
                previewMono: true
                onFontSelected: family => Core.dispatch("config.set", { fontMono: family })
            }
        }
    }
}
