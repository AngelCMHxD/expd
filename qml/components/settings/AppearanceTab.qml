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
                Layout.fillWidth: true
                spacing: 1
                Text {
                    text: "Quick Settings theme button"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: "Show the Dark/Light mode button next to the volume slider on desktops without brightness control"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            TogglePill {
                checked: root.cfg.qsThemeButton !== undefined ? Boolean(root.cfg.qsThemeButton) : true
                onToggled: Core.dispatch("config.set", { qsThemeButton: !(root.cfg.qsThemeButton !== undefined ? Boolean(root.cfg.qsThemeButton) : true) })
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
                    text: "Active: " + root.activeIconThemeLabel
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
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Motion springs"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Tune M3 Expressive morph and pop spring physics live"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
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
        }

        RowLayout {
            Layout.fillWidth: true
            Text { text: "Morph stiffness"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            Item { Layout.fillWidth: true }
            Text { text: Number(root.cfg.morphStiffness || 420).toFixed(0); color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 11 }
        }
        M3ESlider {
            Layout.fillWidth: true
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
            from: 0.40; to: 1.20; stepSize: 0.02
            value: Number(root.cfg.popDampingRatio || 0.68)
            onMoved: Core.dispatch("config.set", { popDampingRatio: value })
        }
    }
}
