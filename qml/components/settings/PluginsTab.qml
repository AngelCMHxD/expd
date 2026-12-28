import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    readonly property var pluginsRoot: Core.plugins || ({})
    readonly property var catalogRoot: Core.pluginCatalog || ({})
    readonly property var catalogItems: (catalogRoot.items !== undefined && catalogRoot.items !== null) ? catalogRoot.items : []
    readonly property var catalogErrors: (catalogRoot.errors !== undefined && catalogRoot.errors !== null) ? catalogRoot.errors : []
    property string activeView: "installed" // "installed" | "discover"
    property string discoverQuery: ""
    readonly property var filteredCatalog: {
        const q = discoverQuery.trim().toLowerCase();
        if (q.length === 0) return catalogItems;
        const out = [];
        for (let i = 0; i < catalogItems.length; i++) {
            const it = catalogItems[i];
            if (!it) continue;
            const hay = (String(it.id || "") + " " + String(it.name || "") + " " + String(it.description || "") + " " + (it.tags || []).join(" ")).toLowerCase();
            if (hay.indexOf(q) !== -1) out.push(it);
        }
        return out;
    }
    readonly property var pluginsCfg: (Core.config && Core.config.plugins) ? Core.config.plugins : ({})
    readonly property var pluginItemsMap: pluginsRoot.items || ({})
    readonly property var pluginList: {
        const out = [];
        for (const id in pluginItemsMap) {
            if (pluginItemsMap[id]) out.push(pluginItemsMap[id]);
        }
        out.sort((a, b) => String(a.id || "").localeCompare(String(b.id || "")));
        return out;
    }

    function schemaKeys(schema) {
        if (!schema) return [];
        const keys = [];
        for (const k in schema) keys.push(k);
        keys.sort();
        return keys;
    }

    function globalValue(pluginId, key, fallback) {
        const settings = pluginsCfg.settings;
        if (settings && settings[pluginId] && settings[pluginId][key] !== undefined) {
            return settings[pluginId][key];
        }
        return fallback;
    }

    function statusColor(status) {
        switch (String(status || "")) {
        case "ok": return Theme.primary;
        case "invalid":
        case "incompatible": return Theme.error;
        default: return Theme.fgSurfaceVariant;
        }
    }

    function statusLabel(status) {
        switch (String(status || "")) {
        case "ok": return "Enabled";
        case "disabled": return "Disabled";
        case "incompatible": return "Incompatible";
        case "invalid": return "Invalid";
        default: return String(status || "Unknown");
        }
    }

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        property bool controlEnabled: true
        signal toggled()

        Layout.preferredWidth: 46
        Layout.preferredHeight: 26
        radius: 13
        opacity: controlEnabled ? 1.0 : 0.45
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
            enabled: tp.controlEnabled
            cursorShape: tp.controlEnabled ? Qt.PointingHandCursor : Qt.ArrowCursor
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

    RowLayout {
        Layout.fillWidth: true
        spacing: 12

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text { text: "Plugins"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 22; font.weight: Font.DemiBold }
            Text { text: "Manage extensions in ~/.config/expd/plugins/"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
        }

        Rectangle {
            Layout.preferredHeight: 32
            Layout.preferredWidth: openDirTxt.implicitWidth + 20
            radius: 16
            color: openDirMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                id: openDirTxt
                anchors.centerIn: parent
                text: "Open folder"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            MouseArea {
                id: openDirMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Core.dispatch("plugin.openDir", {})
            }
        }

        Rectangle {
            Layout.preferredHeight: 32
            Layout.preferredWidth: clearCacheTxt.implicitWidth + 20
            radius: 16
            color: clearCacheMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                id: clearCacheTxt
                anchors.centerIn: parent
                text: "Clear cache"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.Medium
            }

            MouseArea {
                id: clearCacheMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Core.dispatch("plugin.clearCache", {})
            }
        }

        Rectangle {
            Layout.preferredHeight: 32
            Layout.preferredWidth: reloadTxt.implicitWidth + 24
            radius: 16
            color: reloadMouse.containsMouse ? Theme.primary : Theme.primaryContainer
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                id: reloadTxt
                anchors.centerIn: parent
                text: "Reload"
                color: reloadMouse.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                font.family: Theme.fontSans
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }

            MouseArea {
                id: reloadMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Core.dispatch("plugin.reload", {})
            }
        }
    }

    // Installed vs Discover switcher
    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        Repeater {
            model: [
                { id: "installed", label: "Installed (" + root.pluginList.length + ")" },
                { id: "discover", label: "Discover (" + root.catalogItems.length + ")" }
            ]
            delegate: Rectangle {
                required property var modelData
                readonly property bool selected: root.activeView === modelData.id
                Layout.preferredHeight: 30
                Layout.preferredWidth: tabTxt.implicitWidth + 24
                radius: 15
                color: selected ? Theme.primaryContainer : (tabMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    id: tabTxt
                    anchors.centerIn: parent
                    text: modelData.label
                    color: selected ? Theme.fgPrimaryContainer : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: selected ? Font.DemiBold : Font.Medium
                }

                MouseArea {
                    id: tabMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        root.activeView = modelData.id;
                        if (modelData.id === "discover" && root.catalogItems.length === 0) {
                            Core.dispatch("plugin.catalog.refresh", { force: false });
                        }
                    }
                }
            }
        }

        Item { Layout.fillWidth: true }

        Rectangle {
            visible: root.activeView === "discover"
            Layout.preferredHeight: 30
            Layout.preferredWidth: refCatTxt.implicitWidth + 20
            radius: 15
            color: refCatMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
            Text {
                id: refCatTxt
                anchors.centerIn: parent
                text: "Refresh catalog"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
            MouseArea {
                id: refCatMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Core.dispatch("plugin.catalog.refresh", { force: true })
            }
        }
    }

    // Discover view
    ColumnLayout {
        visible: root.activeView === "discover"
        Layout.fillWidth: true
        spacing: 12

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            radius: 17
            color: Theme.surfaceContainerHigh
            border.width: 1
            border.color: discoverSearch.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)

            TextInput {
                id: discoverSearch
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 14
                verticalAlignment: Text.AlignVCenter
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                clip: true
                text: root.discoverQuery
                onTextChanged: root.discoverQuery = text

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: discoverSearch.text.length === 0
                    text: "Search plugins by name, id, or tag…"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }
            }
        }

        SettingCard {
            visible: root.filteredCatalog.length === 0
            Text {
                text: root.catalogErrors.length > 0 ? "Could not load catalog" : "No catalog plugins found"
                color: root.catalogErrors.length > 0 ? Theme.error : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.Medium
            }
            Text {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: root.catalogErrors.length > 0
                    ? root.catalogErrors.join("\n")
                    : "Click Refresh catalog to fetch plugins from AngelCMHxD/expd-plugins."
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 11
            }
        }

        Repeater {
            model: root.filteredCatalog
            delegate: SettingCard {
                id: dCard
                required property var modelData
                readonly property string iconUrl: String(modelData.iconUrl || "")
                readonly property bool iconTint: modelData.iconTint !== false
                readonly property bool installed: Boolean(modelData.installed)
                readonly property bool updateAvailable: Boolean(modelData.updateAvailable)
                readonly property bool compatible: modelData.compatible !== false

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    Rectangle {
                        visible: dCard.iconUrl.length > 0
                        Layout.preferredWidth: 32
                        Layout.preferredHeight: 32
                        radius: 10
                        color: Theme.surfaceContainerHigh

                        Image {
                            id: dIconImg
                            anchors.centerIn: parent
                            width: 20
                            height: 20
                            visible: dCard.iconUrl.startsWith("file://") && !(dCard.iconTint && dCard.iconUrl.toLowerCase().endsWith(".svg"))
                            source: dCard.iconUrl.startsWith("file://") ? dCard.iconUrl : ""
                            sourceSize.width: 40
                            sourceSize.height: 40
                            fillMode: Image.PreserveAspectFit
                        }

                        MultiEffect {
                            anchors.fill: dIconImg
                            source: dIconImg
                            visible: dCard.iconUrl.startsWith("file://") && dCard.iconTint && dCard.iconUrl.toLowerCase().endsWith(".svg")
                            colorization: 1.0
                            colorizationColor: Theme.fgSurface
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        RowLayout {
                            spacing: 8
                            Text {
                                text: String(dCard.modelData.name || dCard.modelData.id || "")
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 14
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: "v" + String(dCard.modelData.version || "")
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                            }
                            Text {
                                visible: String(dCard.modelData.author || "").length > 0
                                text: "by " + String(dCard.modelData.author || "")
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: String(dCard.modelData.description || "")
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }
                    }

                    Rectangle {
                        Layout.preferredHeight: 28
                        Layout.preferredWidth: actTxt.implicitWidth + 18
                        radius: 14
                        opacity: dCard.compatible ? 1.0 : 0.45
                        color: dCard.installed && !dCard.updateAvailable
                            ? Theme.surfaceContainerHigh
                            : (actMouse.containsMouse ? Theme.primary : Theme.primaryContainer)

                        Text {
                            id: actTxt
                            anchors.centerIn: parent
                            text: !dCard.compatible
                                ? "API v" + String(dCard.modelData.pluginApiMinver || "?")
                                : (dCard.updateAvailable ? "Update" : (dCard.installed ? "Remove" : "Install"))
                            color: dCard.installed && !dCard.updateAvailable
                                ? Theme.fgSurface
                                : (actMouse.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer)
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }

                        MouseArea {
                            id: actMouse
                            anchors.fill: parent
                            enabled: dCard.compatible
                            hoverEnabled: true
                            cursorShape: dCard.compatible ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: {
                                if (dCard.installed && !dCard.updateAvailable) {
                                    Core.dispatch("plugin.catalog.remove", { pluginId: String(dCard.modelData.id || "") });
                                } else {
                                    Core.dispatch("plugin.catalog.install", { pluginId: String(dCard.modelData.id || "") });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    SettingCard {
        visible: root.activeView === "installed" && root.pluginList.length === 0
        Text {
            text: "No plugins found"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 13
            font.weight: Font.Medium
        }
        Text {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap
            text: "Drop a plugin folder containing manifest.json into ~/.config/expd/plugins/ and click Reload."
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
        }
    }

    Repeater {
        model: root.pluginList

        delegate: SettingCard {
            id: pCard
            required property var modelData
            visible: root.activeView === "installed"
            readonly property string pid: String(modelData.id || "")
            readonly property string status: String(modelData.status || "disabled")
            readonly property bool isEnabled: Boolean(modelData.enabled)
            readonly property bool isHealthy: status === "ok"
            readonly property var barSlots: (modelData.barSlots !== undefined && modelData.barSlots !== null) ? modelData.barSlots : []
            readonly property var widgetSlots: (modelData.widgetSlots !== undefined && modelData.widgetSlots !== null) ? modelData.widgetSlots : []
            readonly property var ipcList: (modelData.ipc !== undefined && modelData.ipc !== null) ? modelData.ipc : []
            readonly property var schema: modelData.configSchema || ({})
            readonly property var sKeys: root.schemaKeys(schema)
            readonly property string iconSpec: String(modelData.icon || "")
            readonly property bool iconTint: modelData.iconTint !== false
            readonly property var logsList: (modelData.logs !== undefined && modelData.logs !== null) ? modelData.logs : []
            property bool showLogs: false
            readonly property string runtimeError: {
                const errs = [];
                if (String(modelData.dataError || "").length > 0) errs.push(String(modelData.dataError));
                for (let i = 0; i < barSlots.length; i++) {
                    const e = String(barSlots[i].error || "");
                    if (e.length > 0 && errs.indexOf(e) === -1) errs.push("bar:" + barSlots[i].id + " — " + e);
                }
                for (let i = 0; i < widgetSlots.length; i++) {
                    const e = String(widgetSlots[i].error || "");
                    if (e.length > 0 && errs.indexOf(e) === -1) errs.push("widget:" + widgetSlots[i].id + " — " + e);
                }
                return errs.join("\n");
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10

                Rectangle {
                    visible: pCard.iconSpec.length > 0
                    Layout.preferredWidth: 32
                    Layout.preferredHeight: 32
                    radius: 10
                    color: Theme.surfaceContainerHigh

                    Image {
                        id: fileIconImg
                        anchors.centerIn: parent
                        width: 20
                        height: 20
                        visible: pCard.iconSpec.startsWith("file://") && !(pCard.iconTint && pCard.iconSpec.toLowerCase().endsWith(".svg"))
                        source: pCard.iconSpec.startsWith("file://") ? pCard.iconSpec : ""
                        sourceSize.width: 40
                        sourceSize.height: 40
                        fillMode: Image.PreserveAspectFit
                    }

                    MultiEffect {
                        anchors.fill: fileIconImg
                        source: fileIconImg
                        visible: pCard.iconSpec.startsWith("file://") && pCard.iconTint && pCard.iconSpec.toLowerCase().endsWith(".svg")
                        colorization: 1.0
                        colorizationColor: Theme.fgSurface
                    }

                    Image {
                        anchors.centerIn: parent
                        width: 20
                        height: 20
                        visible: !pCard.iconSpec.startsWith("file://")
                        source: !pCard.iconSpec.startsWith("file://") ? ("image://expressive/icon/" + encodeURIComponent(pCard.iconSpec)) : ""
                        fillMode: Image.PreserveAspectFit
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    RowLayout {
                        spacing: 8
                        Text {
                            text: String(pCard.modelData.name || pCard.pid)
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 14
                            font.weight: Font.DemiBold
                        }
                        Text {
                            visible: String(pCard.modelData.version || "").length > 0
                            text: "v" + String(pCard.modelData.version || "")
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }
                        Rectangle {
                            Layout.preferredHeight: 18
                            Layout.preferredWidth: stTxt.implicitWidth + 12
                            radius: 9
                            color: Theme.alpha(root.statusColor(pCard.status), 0.18)
                            Text {
                                id: stTxt
                                anchors.centerIn: parent
                                text: root.statusLabel(pCard.status)
                                color: root.statusColor(pCard.status)
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }
                    }

                    Text {
                        visible: String(pCard.modelData.description || "").length > 0
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: String(pCard.modelData.description || "")
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                }

                Rectangle {
                    visible: pCard.logsList.length > 0
                    Layout.preferredHeight: 28
                    Layout.preferredWidth: logsTxt.implicitWidth + 14
                    radius: 14
                    color: pCard.showLogs ? Theme.primaryContainer : (logsMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Text {
                        id: logsTxt
                        anchors.centerIn: parent
                        text: "Logs (" + pCard.logsList.length + ")"
                        color: pCard.showLogs ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                    MouseArea {
                        id: logsMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: pCard.showLogs = !pCard.showLogs
                    }
                }

                Rectangle {
                    visible: pCard.isHealthy
                    Layout.preferredHeight: 28
                    Layout.preferredWidth: pReloadTxt.implicitWidth + 14
                    radius: 14
                    color: pReloadMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Text {
                        id: pReloadTxt
                        anchors.centerIn: parent
                        text: "Reload"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                    MouseArea {
                        id: pReloadMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("plugin.reload", { pluginId: pCard.pid })
                    }
                }

                Rectangle {
                    visible: pCard.isHealthy
                    Layout.preferredHeight: 28
                    Layout.preferredWidth: rfTxt.implicitWidth + 16
                    radius: 14
                    color: rfMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Text {
                        id: rfTxt
                        anchors.centerIn: parent
                        text: "Refresh"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                    MouseArea {
                        id: rfMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("plugin.refresh", { pluginId: pCard.pid })
                    }
                }

                TogglePill {
                    checked: pCard.isEnabled
                    controlEnabled: pCard.isEnabled || pCard.status === "disabled"
                    onToggled: {
                        if (pCard.isEnabled) {
                            Core.dispatch("plugin.disable", { pluginId: pCard.pid });
                        } else {
                            Core.dispatch("plugin.enable", { pluginId: pCard.pid });
                        }
                    }
                }
            }

            // Error banner if manifest/path validation failed or runtime dataSource errored
            Text {
                visible: String(pCard.modelData.error || "").length > 0 || pCard.runtimeError.length > 0
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                text: {
                    const parts = [];
                    if (String(pCard.modelData.error || "").length > 0) parts.push(String(pCard.modelData.error));
                    if (pCard.runtimeError.length > 0) parts.push(pCard.runtimeError);
                    return parts.join("\n");
                }
                color: Theme.error
                font.family: Theme.fontMono
                font.pixelSize: 11
            }

            // Collapsible per-plugin log viewer
            Rectangle {
                visible: pCard.showLogs && pCard.logsList.length > 0
                Layout.fillWidth: true
                implicitHeight: Math.min(180, logsBody.implicitHeight + 16)
                radius: 10
                color: Theme.surfaceContainerHighest
                clip: true

                Flickable {
                    anchors.fill: parent
                    anchors.margins: 8
                    contentHeight: logsBody.implicitHeight
                    clip: true

                    Text {
                        id: logsBody
                        width: parent.width
                        wrapMode: Text.WordWrap
                        text: pCard.logsList.join("\n")
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                    }
                }
            }

            // Declared slot chips
            Flow {
                Layout.fillWidth: true
                spacing: 6
                visible: pCard.barSlots.length > 0 || pCard.widgetSlots.length > 0

                Repeater {
                    model: pCard.barSlots
                    delegate: Rectangle {
                        required property var modelData
                        height: 22
                        width: bsTxt.implicitWidth + 14
                        radius: 11
                        color: Theme.surfaceContainerHigh
                        Text {
                            id: bsTxt
                            anchors.centerIn: parent
                            text: "bar: " + String(modelData.name || modelData.id || "")
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                        }
                    }
                }

                Repeater {
                    model: pCard.widgetSlots
                    delegate: Rectangle {
                        required property var modelData
                        height: 22
                        width: wsTxt.implicitWidth + 14
                        radius: 11
                        color: Theme.surfaceContainerHigh
                        Text {
                            id: wsTxt
                            anchors.centerIn: parent
                            text: "widget: " + String(modelData.name || modelData.id || "")
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                        }
                    }
                }

                Repeater {
                    model: pCard.ipcList
                    delegate: Rectangle {
                        required property var modelData
                        height: 22
                        width: ipcTxt.implicitWidth + 14
                        radius: 11
                        color: Theme.alpha(Theme.tertiary, 0.16)
                        Text {
                            id: ipcTxt
                            anchors.centerIn: parent
                            text: "ipc: " + String(modelData.name || "")
                            color: Theme.tertiary
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                        }
                    }
                }
            }

            // Auto-rendered global configSchema controls
            Rectangle {
                visible: pCard.sKeys.length > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: Theme.alpha(Theme.outlineVariant, 0.3)
            }

            Repeater {
                model: pCard.sKeys

                delegate: RowLayout {
                    id: fRow
                    required property string modelData
                    readonly property var field: pCard.schema[modelData] || ({})
                    readonly property string fType: String(field.type || "string")
                    readonly property string fLabel: String(field.label || modelData)
                    readonly property var curVal: root.globalValue(pCard.pid, modelData, field.default)

                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        text: fRow.fLabel
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                    }

                    Item { Layout.fillWidth: true }

                    // bool
                    TogglePill {
                        visible: fRow.fType === "bool"
                        checked: Boolean(fRow.curVal)
                        onToggled: Core.dispatch("plugin.setConfig", {
                            pluginId: pCard.pid,
                            key: fRow.modelData,
                            value: !Boolean(fRow.curVal),
                            scope: "global"
                        })
                    }

                    // enum
                    RowLayout {
                        visible: fRow.fType === "enum"
                        spacing: 6
                        Repeater {
                            model: (fRow.field.values !== undefined && fRow.field.values !== null) ? fRow.field.values : []
                            delegate: Rectangle {
                                required property var modelData
                                readonly property bool sel: String(fRow.curVal) === String(modelData)
                                Layout.preferredHeight: 26
                                Layout.preferredWidth: evTxt.implicitWidth + 14
                                radius: 13
                                color: sel ? Theme.primaryContainer : Theme.surfaceContainerHigh
                                Text {
                                    id: evTxt
                                    anchors.centerIn: parent
                                    text: String(modelData)
                                    color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: sel ? Font.DemiBold : Font.Medium
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Core.dispatch("plugin.setConfig", {
                                        pluginId: pCard.pid,
                                        key: fRow.modelData,
                                        value: String(modelData),
                                        scope: "global"
                                    })
                                }
                            }
                        }
                    }

                    // string / int
                    Rectangle {
                        visible: fRow.fType === "string" || fRow.fType === "int"
                        Layout.preferredWidth: 190
                        Layout.preferredHeight: 28
                        radius: 8
                        color: Theme.surfaceContainerHigh
                        border.width: 1
                        border.color: inputBox.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.45)

                        TextInput {
                            id: inputBox
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            verticalAlignment: TextInput.AlignVCenter
                            color: Theme.fgSurface
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            clip: true
                            selectByMouse: true
                            text: fRow.curVal !== undefined && fRow.curVal !== null ? String(fRow.curVal) : ""
                            onEditingFinished: {
                                const parsed = fRow.fType === "int" ? parseInt(text, 10) : text;
                                if (fRow.fType === "int" && isNaN(parsed)) return;
                                Core.dispatch("plugin.setConfig", {
                                    pluginId: pCard.pid,
                                    key: fRow.modelData,
                                    value: parsed,
                                    scope: "global"
                                });
                            }
                        }
                    }
                }
            }
        }
    }
}
