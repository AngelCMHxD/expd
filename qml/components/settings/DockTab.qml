import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var cfg: Core.config || ({})
    readonly property string dockMode: String(cfg.dockMode || "popup")
    readonly property string dockTooltips: String(cfg.dockTooltips || "name")
    readonly property bool dockAllMonitors: Boolean(cfg.dockAllMonitors)
    readonly property bool dockGameMode: Boolean(cfg.dockGameMode)
    readonly property var dockSuppressApps: cfg.dockSuppressApps || []
    readonly property string launcherMonitor: String(cfg.launcherMonitor || "primary")
    readonly property var pinnedApps: cfg.pinnedApps || []
    property bool excludeDropOpen: false

    readonly property var openWindowChoices: {
        const wins = (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : [];
        const seen = {};
        const out = [];
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            if (!w || w.scratchpad) continue;
            const appId = String(w.appId || "").trim();
            const title = String(w.title || "").trim();
            const key = (appId + "|" + title).toLowerCase();
            if (!key || key === "|" || seen[key]) continue;
            seen[key] = true;
            out.push({
                appId: appId,
                title: title,
                primaryPattern: appId.length > 0 ? appId : title,
                hasSeparateTitle: appId.length > 0 && title.length > 0 && title.toLowerCase() !== appId.toLowerCase()
            });
        }
        return out;
    }

    function hasSuppressPattern(pat) {
        const lo = String(pat || "").trim().toLowerCase();
        if (!lo) return false;
        for (let i = 0; i < dockSuppressApps.length; i++) {
            if (String(dockSuppressApps[i] || "").trim().toLowerCase() === lo) return true;
        }
        return false;
    }

    function addSuppressPattern(pat) {
        const trimmed = String(pat || "").trim();
        if (!trimmed || hasSuppressPattern(trimmed)) return;
        const next = dockSuppressApps.slice();
        next.push(trimmed);
        Core.dispatch("config.set", { dockSuppressApps: next });
    }

    function removeSuppressPattern(pat) {
        const lo = String(pat || "").trim().toLowerCase();
        const next = [];
        for (let i = 0; i < dockSuppressApps.length; i++) {
            if (String(dockSuppressApps[i] || "").trim().toLowerCase() !== lo) {
                next.push(dockSuppressApps[i]);
            }
        }
        Core.dispatch("config.set", { dockSuppressApps: next });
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

    ColumnLayout {
        spacing: 2
        Text {
            text: "Dock"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 22
            font.weight: Font.DemiBold
        }
        Text {
            text: "Taskbar visibility mode, tooltips, and pinned applications"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
        }
    }

    SettingCard {
        Text {
            text: "Dock mode"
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
                    { id: "popup", label: "Pop-up", desc: "Reveal on bottom hover" },
                    { id: "always", label: "Always visible", desc: "Reserve screen space" },
                    { id: "off", label: "Hidden", desc: "Disable taskbar" }
                ]

                delegate: Rectangle {
                    id: modeCard
                    required property var modelData
                    readonly property bool sel: root.dockMode === modelData.id
                    Layout.fillWidth: true
                    Layout.preferredHeight: 62
                    radius: sel ? 18 : 12
                    color: sel
                        ? Theme.primaryContainer
                        : (modeM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    border.width: sel ? 1 : 0
                    border.color: Theme.alpha(Theme.primary, 0.45)

                    Behavior on radius { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 2
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: modeCard.modelData.label
                            color: modeCard.sel ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: modeCard.modelData.desc
                            color: modeCard.sel ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }

                    MouseArea {
                        id: modeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("dock.setMode", { mode: modeCard.modelData.id });
                        }
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            Text { text: "Taskbar tooltips"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [{ id: "none", label: "None" }, { id: "name", label: "Name" }, { id: "window", label: "Window" }]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.dockTooltips === modelData.id
                    Layout.preferredHeight: 28; Layout.preferredWidth: ttTxt.implicitWidth + 18; radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: ttTxt; anchors.centerIn: parent; text: modelData.label; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("config.set", { dockTooltips: modelData.id });
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        Text {
            text: "Multi-monitor"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.DemiBold
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Show dock on all monitors"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
                Text {
                    text: "Spawn the taskbar on secondary displays as well as the primary screen"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            TogglePill {
                checked: root.dockAllMonitors
                onToggled: Core.dispatch("config.set", { dockAllMonitors: !root.dockAllMonitors })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            ColumnLayout {
                spacing: 1
                Text {
                    text: "Launcher monitor"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
                Text {
                    text: "Open launcher on the primary screen or follow your active monitor"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
            Item { Layout.fillWidth: true }
            Repeater {
                model: [{ id: "primary", label: "Primary" }, { id: "active", label: "Active monitor" }]
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.launcherMonitor === modelData.id
                    Layout.preferredHeight: 28; Layout.preferredWidth: lmTxt.implicitWidth + 18; radius: 14
                    color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                    Text { id: lmTxt; anchors.centerIn: parent; text: modelData.label; color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: sel ? Font.DemiBold : Font.Medium }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            Core.playSound("settingsButton", 0);
                            Core.dispatch("config.set", { launcherMonitor: modelData.id });
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Text {
                    text: "Game Mode"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }
                Text {
                    Layout.fillWidth: true
                    text: "Suppress and unmap the dock on all monitors so bottom-edge mouse movement never triggers it. Also available as a Quick Settings tile or via `expd game-mode`."
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    wrapMode: Text.WordWrap
                }
            }
            TogglePill {
                checked: root.dockGameMode
                onToggled: Core.dispatch("config.set", { dockGameMode: !root.dockGameMode })
            }
        }

        Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 1; color: Theme.alpha(Theme.outlineVariant, 0.3) }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 8

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text {
                        text: "Excluded windows & apps"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Automatically suppress the dock when a focused window's app ID or title matches (fullscreen, borderless, and game-tagged windows are always suppressed)"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                    }
                }
                Text {
                    text: root.dockSuppressApps.length + " rules"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }

            // Dropdown to pick from currently open windows
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 36
                radius: 12
                color: openWinDropM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                border.width: root.excludeDropOpen ? 1 : 0
                border.color: Theme.alpha(Theme.primary, 0.45)

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 10
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        text: root.openWindowChoices.length > 0
                            ? ("Pick an open window to exclude (" + root.openWindowChoices.length + " open)")
                            : "No open windows detected"
                        color: root.openWindowChoices.length > 0 ? Theme.fgSurface : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }

                    VectorIcon {
                        name: root.excludeDropOpen ? "chevronDown" : "chevronRight"
                        iconSize: 12
                        color: Theme.fgSurfaceVariant
                    }
                }

                MouseArea {
                    id: openWinDropM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        root.excludeDropOpen = !root.excludeDropOpen;
                    }
                }
            }

            // Open windows dropdown list
            Rectangle {
                visible: root.excludeDropOpen
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(220, openWinCol.implicitHeight + 12)
                radius: 12
                color: Theme.surfaceContainer
                border.width: 1
                border.color: Theme.alpha(Theme.outlineVariant, 0.35)
                clip: true

                Flickable {
                    anchors.fill: parent
                    anchors.margins: 6
                    contentWidth: width
                    contentHeight: openWinCol.implicitHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds

                    ColumnLayout {
                        id: openWinCol
                        width: parent.width
                        spacing: 4

                        Text {
                            visible: root.openWindowChoices.length === 0
                            Layout.fillWidth: true
                            Layout.margins: 6
                            text: "Open a game or app first, then select it here."
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }

                        Repeater {
                            model: root.openWindowChoices
                            delegate: Rectangle {
                                id: winChoiceRow
                                required property var modelData
                                readonly property bool appAdded: root.hasSuppressPattern(modelData.primaryPattern)
                                readonly property bool titleAdded: modelData.hasSeparateTitle && root.hasSuppressPattern(modelData.title)
                                Layout.fillWidth: true
                                Layout.preferredHeight: 42
                                radius: 10
                                color: winChoiceM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh

                                MouseArea {
                                    id: winChoiceM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    acceptedButtons: Qt.NoButton
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    spacing: 8

                                    AppIcon {
                                        width: 22
                                        height: 22
                                        appId: winChoiceRow.modelData.appId
                                        fallbackName: winChoiceRow.modelData.title || winChoiceRow.modelData.appId
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 0
                                        Text {
                                            Layout.fillWidth: true
                                            text: winChoiceRow.modelData.title || winChoiceRow.modelData.appId
                                            elide: Text.ElideRight
                                            color: Theme.fgSurface
                                            font.family: Theme.fontSans
                                            font.pixelSize: 11
                                            font.weight: Font.Medium
                                        }
                                        Text {
                                            visible: winChoiceRow.modelData.appId.length > 0
                                            Layout.fillWidth: true
                                            text: winChoiceRow.modelData.appId
                                            elide: Text.ElideRight
                                            color: Theme.fgSurfaceVariant
                                            font.family: Theme.fontMono
                                            font.pixelSize: 10
                                        }
                                    }

                                    // Add by App ID (or primary pattern)
                                    Rectangle {
                                        Layout.preferredHeight: 24
                                        Layout.preferredWidth: addAppTxt.implicitWidth + 14
                                        radius: 12
                                        color: winChoiceRow.appAdded
                                            ? Theme.alpha(Theme.primary, 0.18)
                                            : (addAppM.containsMouse ? Theme.primary : Theme.primaryContainer)
                                        Text {
                                            id: addAppTxt
                                            anchors.centerIn: parent
                                            text: winChoiceRow.appAdded ? "Added" : (winChoiceRow.modelData.appId ? "+ App" : "+ Exclude")
                                            color: winChoiceRow.appAdded
                                                ? Theme.primary
                                                : (addAppM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer)
                                            font.family: Theme.fontSans
                                            font.pixelSize: 10
                                            font.weight: Font.DemiBold
                                        }
                                        MouseArea {
                                            id: addAppM
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                Core.playSound("settingsButton", 0);
                                                root.addSuppressPattern(winChoiceRow.modelData.primaryPattern);
                                            }
                                        }
                                    }

                                    // Optional: add by window title (useful for Wine/Darling/Proton generic app_ids)
                                    Rectangle {
                                        visible: winChoiceRow.modelData.hasSeparateTitle
                                        Layout.preferredHeight: 24
                                        Layout.preferredWidth: addTitleTxt.implicitWidth + 14
                                        radius: 12
                                        color: winChoiceRow.titleAdded
                                            ? Theme.alpha(Theme.primary, 0.18)
                                            : (addTitleM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer)
                                        border.width: 1
                                        border.color: Theme.alpha(Theme.outlineVariant, 0.45)
                                        Text {
                                            id: addTitleTxt
                                            anchors.centerIn: parent
                                            text: winChoiceRow.titleAdded ? "Title ✓" : "+ Title"
                                            color: winChoiceRow.titleAdded ? Theme.primary : Theme.fgSurface
                                            font.family: Theme.fontSans
                                            font.pixelSize: 10
                                            font.weight: Font.Medium
                                        }
                                        MouseArea {
                                            id: addTitleM
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                Core.playSound("settingsButton", 0);
                                                root.addSuppressPattern(winChoiceRow.modelData.title);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Manual pattern input (app_id or title substring, e.g. "league", "darling")
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: 10
                    color: Theme.surfaceContainerHigh
                    border.width: customExcludeInput.activeFocus ? 1 : 0
                    border.color: Theme.primary

                    TextInput {
                        id: customExcludeInput
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        selectByMouse: true
                        clip: true
                        onAccepted: {
                            const v = text.trim();
                            if (v.length > 0) {
                                Core.playSound("settingsButton", 0);
                                root.addSuppressPattern(v);
                                text = "";
                            }
                        }

                        Text {
                            visible: customExcludeInput.text.length === 0
                            anchors.fill: parent
                            verticalAlignment: Text.AlignVCenter
                            text: "Add app ID or title substring (e.g. league, darling)…"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                    }
                }

                Rectangle {
                    Layout.preferredHeight: 34
                    Layout.preferredWidth: addCustomTxt.implicitWidth + 22
                    radius: 10
                    color: customExcludeInput.text.trim().length > 0
                        ? Theme.primaryContainer
                        : Theme.surfaceContainerHigh
                    opacity: customExcludeInput.text.trim().length > 0 ? 1.0 : 0.6

                    Text {
                        id: addCustomTxt
                        anchors.centerIn: parent
                        text: "Add"
                        color: customExcludeInput.text.trim().length > 0
                            ? Theme.fgPrimaryContainer
                            : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const v = customExcludeInput.text.trim();
                            if (v.length > 0) {
                                Core.playSound("settingsButton", 0);
                                root.addSuppressPattern(v);
                                customExcludeInput.text = "";
                            }
                        }
                    }
                }
            }

            // Active exclusion rules list
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: root.dockSuppressApps

                    delegate: Rectangle {
                        id: exRow
                        required property string modelData
                        Layout.fillWidth: true
                        Layout.preferredHeight: 36
                        radius: 10
                        color: Theme.surfaceContainerHigh

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 8

                            VectorIcon {
                                name: "gamemode"
                                iconSize: 14
                                color: Theme.primary
                            }

                            Text {
                                Layout.fillWidth: true
                                text: exRow.modelData
                                elide: Text.ElideRight
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                            }

                            Rectangle {
                                Layout.preferredWidth: 24
                                Layout.preferredHeight: 24
                                radius: 12
                                color: exRmM.containsMouse ? Theme.alpha(Theme.error, 0.18) : "transparent"

                                VectorIcon {
                                    anchors.centerIn: parent
                                    name: "close"
                                    iconSize: 10
                                    color: exRmM.containsMouse ? Theme.error : Theme.fgSurfaceVariant
                                }

                                MouseArea {
                                    id: exRmM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onEntered: Core.playSound("hover", 0)
                                    onClicked: {
                                        Core.playSound("settingsButton", 0);
                                        root.removeSuppressPattern(exRow.modelData);
                                    }
                                }
                            }
                        }
                    }
                }

                Text {
                    visible: root.dockSuppressApps.length === 0
                    text: "No excluded windows yet."
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
        }
    }

    SettingCard {
        RowLayout {
            Layout.fillWidth: true
            Text {
                Layout.fillWidth: true
                text: "Pinned apps"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
            Text {
                text: root.pinnedApps.length + " pinned"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6

            Repeater {
                model: root.pinnedApps

                delegate: Rectangle {
                    id: pinRow
                    required property string modelData
                    Layout.fillWidth: true
                    Layout.preferredHeight: 42
                    radius: 12
                    color: Theme.surfaceContainerHigh

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 10

                        AppIcon {
                            width: 24
                            height: 24
                            appId: pinRow.modelData
                            fallbackName: pinRow.modelData
                        }

                        Text {
                            Layout.fillWidth: true
                            text: pinRow.modelData
                            elide: Text.ElideRight
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                        }

                        Rectangle {
                            Layout.preferredWidth: 26
                            Layout.preferredHeight: 26
                            radius: 13
                            color: rmM.containsMouse ? Theme.alpha(Theme.error, 0.18) : "transparent"

                            VectorIcon {
                                anchors.centerIn: parent
                                name: "close"
                                iconSize: 11
                                color: rmM.containsMouse ? Theme.error : Theme.fgSurfaceVariant
                            }

                            MouseArea {
                                id: rmM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: Core.playSound("hover", 0)
                                onClicked: {
                                    Core.playSound("settingsButton", 0);
                                    Core.dispatch("dock.unpinApp", { appId: pinRow.modelData });
                                }
                            }
                        }
                    }
                }
            }

            Text {
                visible: root.pinnedApps.length === 0
                text: "No pinned apps yet. Right-click any app in the launcher or dock to pin it."
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }
    }
}
