import QtQuick
import QtQuick.Layouts
import "../../theme"
import ".."

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property bool isDark: Boolean(cfg.darkMode)
    readonly property bool vizOn: Boolean(cfg.visualizerEnabled)
    readonly property string currentIconTheme: String(cfg.iconTheme || "")
    property var installedIconThemes: Core.availableIconThemes()
    readonly property string currentCursorTheme: String(cfg.cursorTheme || "")
    readonly property int currentCursorSize: Math.max(16, Math.min(64, Math.round(Number(cfg.cursorSize || 24))))
    property var installedCursorThemes: Core.availableCursorThemes()
    readonly property var cursorCatalog: Core.cursorCatalog || ({})
    readonly property var cursorCatalogItems: (cursorCatalog && cursorCatalog.items && cursorCatalog.items.length !== undefined) ? cursorCatalog.items : []
    readonly property bool cursorCatalogBusy: Boolean(cursorCatalog && cursorCatalog.busy)
    readonly property string cursorCatalogBusyId: String((cursorCatalog && cursorCatalog.busyId) || "")
    readonly property string cursorCatalogPhase: String((cursorCatalog && cursorCatalog.phase) || "")
    readonly property real cursorCatalogProgress: Number((cursorCatalog && cursorCatalog.progress) || 0)
    readonly property string cursorCatalogError: String((cursorCatalog && cursorCatalog.error) || "")
    readonly property int _cursorCatalogRev: Number((cursorCatalog && cursorCatalog.revision) || 0)
    property bool cursorCatalogOpen: false
    on_CursorCatalogRevChanged: {
        installedCursorThemes = Core.availableCursorThemes();
    }
    onCurrentCursorSizeChanged: {
        if (cursorSizeSlider && !cursorSizeSlider.pressed) {
            cursorSizeSlider.value = currentCursorSize;
        }
    }

    readonly property var previewApps: {
        const apps = Core.apps || [];
        const picked = [];
        const seen = {};
        for (let i = 0; i < apps.length && picked.length < 4; i++) {
            const a = apps[i];
            if (!a || !a.id) continue;
            const id = String(a.id);
            if (!seen[id] && a.icon && String(a.icon).length > 0) {
                seen[id] = true;
                picked.push(id);
            }
        }
        if (picked.length > 0) return picked;
        return ["firefox", "org.gnome.Files", "org.kde.konsole", "code"];
    }

    readonly property string activeIconThemeLabel: {
        if (currentIconTheme.length > 0) {
            for (let i = 0; i < installedIconThemes.length; i++) {
                if (String(installedIconThemes[i].id || "") === currentIconTheme) {
                    return String(installedIconThemes[i].name || currentIconTheme);
                }
            }
            return currentIconTheme;
        }
        return Core.systemIconTheme.length > 0
            ? ("System default (" + Core.systemIconTheme + ")")
            : "System default";
    }

    readonly property string activeCursorThemeLabel: {
        if (currentCursorTheme.length > 0) {
            for (let i = 0; i < installedCursorThemes.length; i++) {
                if (String(installedCursorThemes[i].id || "") === currentCursorTheme) {
                    return String(installedCursorThemes[i].name || currentCursorTheme);
                }
            }
            return currentCursorTheme;
        }
        return "System default";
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
            width: 20; height: 20; radius: 10; y: 3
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

    ColumnLayout {
        spacing: 2
        Text {
            text: "Appearance"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Theme mode, audio visualizer, and Material 3 palette"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Dark mode"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Toggle Material 3 surface polarity across the shell"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.isDark
                onToggled: Core.dispatch("theme.toggleDark", {})
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Audio visualizer"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Show the live FFT spectrum bars in the top bar"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.vizOn
                onToggled: Core.dispatch("media.setVisualizer", { enabled: !root.vizOn })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    Layout.fillWidth: true
                    text: "Desktop widgets"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.fillWidth: true
                    text: "Show cards on the wallpaper layer (right-click the desktop to edit)"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: editWidgetsTxt.implicitWidth + 22
                radius: editWidgetsM.pressed ? 10 : 14
                color: Theme.surfaceContainerHigh
                scale: editWidgetsM.pressed ? 0.94 : 1.0
                Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 } }
                Rectangle {
                    anchors.fill: parent
                    radius: parent.radius
                    color: Theme.primaryContainer
                    opacity: editWidgetsM.containsMouse ? 1.0 : 0.0
                    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                }
                Text {
                    id: editWidgetsTxt
                    anchors.centerIn: parent
                    text: "Edit"
                    color: editWidgetsM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
                MouseArea {
                    id: editWidgetsM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        Core.runCommand("widgets-edit");
                    }
                }
            }
            TogglePill {
                checked: Boolean(root.cfg.desktopWidgetsVisible)
                onToggled: Core.dispatch("config.set", { desktopWidgetsVisible: !Boolean(root.cfg.desktopWidgetsVisible) })
            }
        }
    }

    // Icon theme selector with live app icon preview
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Icon theme"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Shell icons only (does not modify GTK/KDE) — Active: " + root.activeIconThemeLabel
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
            // Live preview of icons under the active theme
            RowLayout {
                spacing: 6
                Repeater {
                    model: root.previewApps
                    delegate: Rectangle {
                        required property string modelData
                        Layout.preferredWidth: 30
                        Layout.preferredHeight: 30
                        radius: 8
                        color: Theme.surfaceContainerHigh
                        AppIcon {
                            anchors.centerIn: parent
                            width: 22
                            height: 22
                            appId: parent.modelData
                        }
                    }
                }
            }
            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: refreshIconTxt.implicitWidth + 18
                radius: refreshIconM.pressed ? 10 : 14
                color: refreshIconM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text {
                    id: refreshIconTxt
                    anchors.centerIn: parent
                    text: "Refresh"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: refreshIconM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        root.installedIconThemes = Core.availableIconThemes();
                    }
                }
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: root.installedIconThemes
                delegate: Rectangle {
                    required property var modelData
                    readonly property string themeId: String(modelData.id || "")
                    readonly property string themeName: String(modelData.name || themeId)
                    readonly property bool selected: root.currentIconTheme === themeId

                    height: 30
                    width: chipLabel.implicitWidth + 24
                    radius: chipM.pressed ? 10 : 15
                    color: selected
                        ? Theme.primaryContainer
                        : (chipM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: selected ? 1.5 : 1
                    border.color: selected ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)
                    scale: chipM.pressed ? 0.95 : 1.0

                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
                    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 } }

                    Text {
                        id: chipLabel
                        anchors.centerIn: parent
                        text: parent.themeName
                        color: parent.selected ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: parent.selected ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        id: chipM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("config.set", { iconTheme: parent.themeId });
                        }
                    }
                }
            }
        }
    }

    // Cursor theme & size selector with system and compositor sync
    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Cursor"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Active: " + root.activeCursorThemeLabel + " · " + root.currentCursorSize + " px"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }
            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: refreshCursorTxt.implicitWidth + 18
                radius: refreshCursorM.pressed ? 10 : 14
                color: refreshCursorM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text {
                    id: refreshCursorTxt
                    anchors.centerIn: parent
                    text: "Refresh"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: refreshCursorM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        root.installedCursorThemes = Core.availableCursorThemes();
                    }
                }
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: root.installedCursorThemes
                delegate: Rectangle {
                    required property var modelData
                    readonly property string themeId: String(modelData.id || "")
                    readonly property string themeName: String(modelData.name || themeId)
                    readonly property bool selected: root.currentCursorTheme === themeId

                    height: 30
                    width: cursorChipLabel.implicitWidth + 24
                    radius: cursorChipM.pressed ? 10 : 15
                    color: selected
                        ? Theme.primaryContainer
                        : (cursorChipM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: selected ? 1.5 : 1
                    border.color: selected ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)
                    scale: cursorChipM.pressed ? 0.95 : 1.0

                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
                    Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 } }

                    Text {
                        id: cursorChipLabel
                        anchors.centerIn: parent
                        text: parent.themeName
                        color: parent.selected ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: parent.selected ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        id: cursorChipM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("config.set", { cursorTheme: parent.themeId });
                        }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: Theme.alpha(Theme.outlineVariant, 0.25)
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: "Cursor size"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
            Item { Layout.fillWidth: true }
            RowLayout {
                spacing: 6
                Repeater {
                    model: [16, 24, 32, 40, 48, 64]
                    delegate: Rectangle {
                        required property int modelData
                        readonly property bool selected: root.currentCursorSize === modelData
                        Layout.preferredHeight: 24
                        Layout.preferredWidth: sizePresetTxt.implicitWidth + 14
                        radius: sizePresetM.pressed ? 8 : 12
                        color: selected
                            ? Theme.primaryContainer
                            : (sizePresetM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        border.width: selected ? 1.5 : 1
                        border.color: selected ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)
                        Text {
                            id: sizePresetTxt
                            anchors.centerIn: parent
                            text: String(parent.modelData)
                            color: parent.selected ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                            font.weight: parent.selected ? Font.DemiBold : Font.Medium
                        }
                        MouseArea {
                            id: sizePresetM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("settingsButton", 0);
                                Core.dispatch("config.set", { cursorSize: parent.modelData });
                            }
                        }
                    }
                }
            }
            Text {
                text: Math.round(cursorSizeSlider.pressed ? cursorSizeSlider.value : root.currentCursorSize) + " px"
                color: Theme.primary
                font.family: Theme.fontMono
                font.pixelSize: 11
                Layout.minimumWidth: 38
                horizontalAlignment: Text.AlignRight
            }
        }

        M3ESlider {
            id: cursorSizeSlider
            Layout.fillWidth: true
            from: 16
            to: 64
            stepSize: 2
            value: root.currentCursorSize
            onDragFinished: Core.dispatch("config.set", { cursorSize: Math.round(value) })
        }

        Text {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: "Applies immediately in Umbriel. Some Wayland, Electron, or Qt apps may need to be reopened to pick up updated XCURSOR environment settings."
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 10
            opacity: 0.85
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: Theme.alpha(Theme.outlineVariant, 0.25)
        }

        // Collapsible curated cursor catalog ("Get more cursors")
        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Get more cursors"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Text {
                    text: root.cursorCatalogBusy
                        ? (root.cursorCatalogPhase === "downloading"
                            ? ("Downloading " + root.cursorCatalogBusyId + " (" + Math.round(root.cursorCatalogProgress * 100) + "%)…")
                            : (root.cursorCatalogPhase === "extracting"
                                ? ("Extracting " + root.cursorCatalogBusyId + "…")
                                : ("Removing " + root.cursorCatalogBusyId + "…")))
                        : "Download curated cursor themes into ~/.local/share/icons"
                    color: root.cursorCatalogBusy ? Theme.primary : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
            }

            Rectangle {
                Layout.preferredHeight: 28
                Layout.preferredWidth: catalogToggleRow.implicitWidth + 18
                radius: catalogToggleM.pressed ? 10 : 14
                color: root.cursorCatalogOpen
                    ? Theme.primaryContainer
                    : (catalogToggleM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                border.width: root.cursorCatalogOpen ? 1 : 0
                border.color: Theme.primary

                RowLayout {
                    id: catalogToggleRow
                    anchors.centerIn: parent
                    spacing: 5
                    Text {
                        text: root.cursorCatalogOpen ? "Hide catalog" : "Browse (" + root.cursorCatalogItems.length + ")"
                        color: root.cursorCatalogOpen ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                    Text {
                        text: root.cursorCatalogOpen ? "▴" : "▾"
                        color: root.cursorCatalogOpen ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                    }
                }

                MouseArea {
                    id: catalogToggleM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        root.cursorCatalogOpen = !root.cursorCatalogOpen;
                        if (root.cursorCatalogOpen) {
                            Core.dispatch("cursor.catalogRefresh", {});
                        }
                    }
                }
            }
        }

        // Error banner if network/extraction fails
        Rectangle {
            visible: root.cursorCatalogError.length > 0 && (root.cursorCatalogOpen || root.cursorCatalogBusy)
            Layout.fillWidth: true
            implicitHeight: catalogErrTxt.implicitHeight + 14
            radius: 10
            color: Theme.alpha(Theme.error, 0.14)
            border.width: 1
            border.color: Theme.alpha(Theme.error, 0.55)

            Text {
                id: catalogErrTxt
                anchors.fill: parent
                anchors.margins: 7
                wrapMode: Text.WordWrap
                text: root.cursorCatalogError
                color: Theme.error
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }

        ColumnLayout {
            visible: root.cursorCatalogOpen
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: root.cursorCatalogItems
                delegate: Rectangle {
                    id: catItem
                    required property var modelData
                    readonly property string itemId: String(modelData.id || "")
                    readonly property string itemName: String(modelData.name || itemId)
                    readonly property string itemDesc: String(modelData.description || "")
                    readonly property string itemTone: String(modelData.tone || "dark")
                    readonly property bool isInstalled: Boolean(modelData.installed)
                    readonly property bool isLocal: Boolean(modelData.installedLocal)
                    readonly property bool isActive: root.currentCursorTheme === itemId
                    readonly property bool isWorking: root.cursorCatalogBusy && root.cursorCatalogBusyId === itemId

                    Layout.fillWidth: true
                    implicitHeight: catItemCol.implicitHeight + 16
                    radius: 12
                    color: Theme.surfaceContainerHigh
                    border.width: isActive ? 1.5 : 1
                    border.color: isActive ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.3)

                    ColumnLayout {
                        id: catItemCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 8
                        spacing: 6

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10

                            // Live Xcursor preview (from installed theme or styled vector preview)
                            Rectangle {
                                Layout.preferredWidth: 32
                                Layout.preferredHeight: 32
                                radius: 8
                                color: Theme.surfaceContainerHighest
                                border.width: 1
                                border.color: Theme.alpha(Theme.outlineVariant, 0.3)

                                Image {
                                    anchors.centerIn: parent
                                    width: 22
                                    height: 22
                                    source: "image://expressive/cursor/" + encodeURIComponent(catItem.itemId) + "?v=" + root._cursorCatalogRev
                                    sourceSize: Qt.size(44, 44)
                                    smooth: true
                                    asynchronous: true
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1
                                Text {
                                    text: catItem.itemName
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 12
                                    font.weight: Font.Medium
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: catItem.itemDesc
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }

                            // Working status pill
                            Rectangle {
                                visible: catItem.isWorking
                                Layout.preferredHeight: 26
                                Layout.preferredWidth: workLbl.implicitWidth + 16
                                radius: 13
                                color: Theme.primaryContainer
                                Text {
                                    id: workLbl
                                    anchors.centerIn: parent
                                    text: root.cursorCatalogPhase === "downloading"
                                        ? (Math.round(root.cursorCatalogProgress * 100) + "%")
                                        : (root.cursorCatalogPhase === "extracting" ? "Installing…" : "Removing…")
                                    color: Theme.fgPrimaryContainer
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                }
                            }

                            // Apply / Active button when installed
                            Rectangle {
                                visible: !catItem.isWorking && catItem.isInstalled
                                Layout.preferredHeight: 26
                                Layout.preferredWidth: applyLbl.implicitWidth + 18
                                radius: applyM.pressed ? 9 : 13
                                color: catItem.isActive
                                    ? Theme.primaryContainer
                                    : (applyM.containsMouse ? Theme.primary : Theme.surfaceContainerHighest)
                                border.width: catItem.isActive ? 1 : 0
                                border.color: Theme.primary

                                Text {
                                    id: applyLbl
                                    anchors.centerIn: parent
                                    text: catItem.isActive ? "Active" : "Apply"
                                    color: catItem.isActive
                                        ? Theme.fgPrimaryContainer
                                        : (applyM.containsMouse ? Theme.fgPrimary : Theme.fgSurface)
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: Font.Medium
                                }

                                MouseArea {
                                    id: applyM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: !catItem.isActive
                                    cursorShape: catItem.isActive ? Qt.ArrowCursor : Qt.PointingHandCursor
                                    onEntered: if (!catItem.isActive) Core.playSound("hover", 0)
                                    onClicked: {
                                        Core.playSound("settingsButton", 0);
                                        Core.dispatch("config.set", { cursorTheme: catItem.itemId });
                                    }
                                }
                            }

                            // Remove button (ONLY for locally installed themes in ~/.local/share/icons/)
                            Rectangle {
                                visible: !catItem.isWorking && catItem.isLocal
                                Layout.preferredHeight: 26
                                Layout.preferredWidth: rmLbl.implicitWidth + 16
                                radius: rmM.pressed ? 9 : 13
                                opacity: root.cursorCatalogBusy ? 0.45 : 1.0
                                color: rmM.containsMouse ? Theme.alpha(Theme.error, 0.18) : "transparent"
                                border.width: 1
                                border.color: rmM.containsMouse ? Theme.error : Theme.alpha(Theme.outlineVariant, 0.45)

                                Text {
                                    id: rmLbl
                                    anchors.centerIn: parent
                                    text: "Remove"
                                    color: rmM.containsMouse ? Theme.error : Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                    font.weight: Font.Medium
                                }

                                MouseArea {
                                    id: rmM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: !root.cursorCatalogBusy
                                    cursorShape: Qt.PointingHandCursor
                                    onEntered: Core.playSound("hover", 0)
                                    onClicked: {
                                        Core.playSound("settingsButton", 0);
                                        Core.dispatch("cursor.uninstall", { id: catItem.itemId });
                                    }
                                }
                            }

                            // Install button when not installed
                            Rectangle {
                                visible: !catItem.isWorking && !catItem.isInstalled
                                Layout.preferredHeight: 26
                                Layout.preferredWidth: instLbl.implicitWidth + 18
                                radius: instM.pressed ? 9 : 13
                                opacity: root.cursorCatalogBusy ? 0.45 : 1.0
                                color: instM.containsMouse ? Theme.primary : Theme.primaryContainer

                                Text {
                                    id: instLbl
                                    anchors.centerIn: parent
                                    text: "Install"
                                    color: instM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: Font.Medium
                                }

                                MouseArea {
                                    id: instM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: !root.cursorCatalogBusy
                                    cursorShape: Qt.PointingHandCursor
                                    onEntered: Core.playSound("hover", 0)
                                    onClicked: {
                                        Core.playSound("settingsButton", 0);
                                        Core.dispatch("cursor.install", { id: catItem.itemId });
                                    }
                                }
                            }
                        }

                        // Download / install progress bar
                        Rectangle {
                            visible: catItem.isWorking
                            Layout.fillWidth: true
                            Layout.preferredHeight: 4
                            radius: 2
                            color: Theme.alpha(Theme.outlineVariant, 0.35)
                            clip: true

                            Rectangle {
                                anchors.left: parent.left
                                anchors.top: parent.top
                                anchors.bottom: parent.bottom
                                radius: 2
                                color: Theme.primary
                                width: parent.width * Math.max(0.08, root.cursorCatalogPhase === "downloading" ? root.cursorCatalogProgress : 1.0)
                                Behavior on width { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                            }
                        }
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                text: "Downloaded directly from official GitHub Releases into ~/.local/share/icons/ (no sudo)."
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
                opacity: 0.75
            }
        }
    }

    // Active Material 3 Expressive palette swatches
    SettingCard {
        Text {
            text: "Active palette"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: [
                    { label: "Primary", col: Theme.primary },
                    { label: "Container", col: Theme.primaryContainer },
                    { label: "Secondary", col: Theme.secondary },
                    { label: "Tertiary", col: Theme.tertiary },
                    { label: "Surface", col: Theme.surfaceContainerHigh },
                    { label: "Error", col: Theme.error }
                ]

                delegate: ColumnLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 4
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 38
                        radius: 10
                        color: modelData.col
                        border.width: 1
                        border.color: Theme.alpha(Theme.outlineVariant, 0.3)
                    }
                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: modelData.label
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                    }
                }
            }
        }
    }

    // Interactive motion spring sliders
    SettingCard {
        id: motionCard
        readonly property bool springsOn: root.cfg.springsEnabled !== undefined ? Boolean(root.cfg.springsEnabled) : true
        readonly property real curMorphStiff: Number(root.cfg.morphStiffness || 420)
        readonly property real curMorphDamp: Number(root.cfg.morphDampingRatio || 0.72)
        readonly property real curPopStiff: Number(root.cfg.popStiffness || 480)
        readonly property real curPopDamp: Number(root.cfg.popDampingRatio || 0.68)
        readonly property var motionPresets: [
            { id: "expressive", label: "Expressive", ms: 420, md: 0.72, ps: 480, pd: 0.68 },
            { id: "snappy",     label: "Snappy",     ms: 660, md: 0.88, ps: 700, pd: 0.85 },
            { id: "smooth",     label: "Smooth",     ms: 380, md: 1.05, ps: 420, pd: 1.05 },
            { id: "gentle",     label: "Gentle",     ms: 240, md: 0.82, ps: 280, pd: 0.78 }
        ]
        readonly property string activePresetId: {
            for (let i = 0; i < motionPresets.length; i++) {
                const p = motionPresets[i];
                if (Math.abs(curMorphStiff - p.ms) <= 1 && Math.abs(curMorphDamp - p.md) <= 0.015
                    && Math.abs(curPopStiff - p.ps) <= 1 && Math.abs(curPopDamp - p.pd) <= 0.015) {
                    return p.id;
                }
            }
            return "custom";
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Motion springs"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: motionCard.springsOn
                        ? "Tune M3 Expressive morph and pop spring physics live"
                        : "Springs & transitions are instant while disabled"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: resetTxt.implicitWidth + 20
                radius: 15
                color: resetM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Text {
                    id: resetTxt
                    anchors.centerIn: parent
                    text: "Reset defaults"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: resetM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        Core.dispatch("config.set", { resetMotion: true });
                    }
                }
            }
            TogglePill {
                checked: motionCard.springsOn
                onToggled: Core.dispatch("config.set", { springsEnabled: !motionCard.springsOn })
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 6
            opacity: motionCard.springsOn ? 1.0 : 0.45
            enabled: motionCard.springsOn

            Repeater {
                model: motionCard.motionPresets
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: motionCard.activePresetId === modelData.id
                    height: 28
                    width: mpTxt.implicitWidth + 18
                    radius: 14
                    color: sel ? Theme.primaryContainer : (mpM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: sel ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)
                    Text {
                        id: mpTxt
                        anchors.centerIn: parent
                        text: modelData.label
                        color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: sel ? Font.DemiBold : Font.Medium
                    }
                    MouseArea {
                        id: mpM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("config.set", {
                                morphStiffness: modelData.ms,
                                morphDampingRatio: modelData.md,
                                popStiffness: modelData.ps,
                                popDampingRatio: modelData.pd
                            });
                        }
                    }
                }
            }

            Rectangle {
                visible: motionCard.activePresetId === "custom"
                height: 28
                width: custTxt.implicitWidth + 18
                radius: 14
                color: Theme.primaryContainer
                border.width: 1
                border.color: Theme.alpha(Theme.primary, 0.45)
                Text {
                    id: custTxt
                    anchors.centerIn: parent
                    text: "Custom"
                    color: Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "Morph stiffness"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            Item { Layout.fillWidth: true }
            Text { text: Number(root.cfg.morphStiffness || 420).toFixed(0); color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 11 }
        }
        M3ESlider {
            Layout.fillWidth: true
            enabled: motionCard.springsOn
            opacity: motionCard.springsOn ? 1.0 : 0.45
            from: 180; to: 800; stepSize: 10
            value: Number(root.cfg.morphStiffness || 420)
            onMoved: Core.dispatch("config.set", { morphStiffness: value })
        }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "Morph damping"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            Item { Layout.fillWidth: true }
            Text { text: Number(root.cfg.morphDampingRatio || 0.72).toFixed(2); color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 11 }
        }
        M3ESlider {
            Layout.fillWidth: true
            enabled: motionCard.springsOn
            opacity: motionCard.springsOn ? 1.0 : 0.45
            from: 0.40; to: 1.20; stepSize: 0.02
            value: Number(root.cfg.morphDampingRatio || 0.72)
            onMoved: Core.dispatch("config.set", { morphDampingRatio: value })
        }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "Pop stiffness"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            Item { Layout.fillWidth: true }
            Text { text: Number(root.cfg.popStiffness || 480).toFixed(0); color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 11 }
        }
        M3ESlider {
            Layout.fillWidth: true
            enabled: motionCard.springsOn
            opacity: motionCard.springsOn ? 1.0 : 0.45
            from: 180; to: 800; stepSize: 10
            value: Number(root.cfg.popStiffness || 480)
            onMoved: Core.dispatch("config.set", { popStiffness: value })
        }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "Pop damping"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            Item { Layout.fillWidth: true }
            Text { text: Number(root.cfg.popDampingRatio || 0.68).toFixed(2); color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 11 }
        }
        M3ESlider {
            Layout.fillWidth: true
            enabled: motionCard.springsOn
            opacity: motionCard.springsOn ? 1.0 : 0.45
            from: 0.40; to: 1.20; stepSize: 0.02
            value: Number(root.cfg.popDampingRatio || 0.68)
            onMoved: Core.dispatch("config.set", { popDampingRatio: value })
        }
    }
}
