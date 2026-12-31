import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import ".."
import "../plugins"
import "../../theme"

ColumnLayout {
    id: root
    spacing: 16

    signal openPluginSettings(string pluginId)

    readonly property var pluginsRoot: Core.plugins || ({})
    Component.onCompleted: {
        _syncSubTabsModel();
        if (catalogItems.length === 0) {
            Core.dispatch("plugin.catalog.refresh", { force: false });
        }
    }
    readonly property var catalogRoot: Core.pluginCatalog || ({})
    readonly property var catalogItems: (catalogRoot.items !== undefined && catalogRoot.items !== null) ? catalogRoot.items : []
    readonly property var catalogErrors: (catalogRoot.errors !== undefined && catalogRoot.errors !== null) ? catalogRoot.errors : []
    readonly property var catalogRegistries: (catalogRoot.registries !== undefined && catalogRoot.registries !== null) ? catalogRoot.registries : []
    readonly property string officialCatalogUrl: String(catalogRoot.officialUrl || "")
    property bool showCatalogManager: false
    property string newCatalogUrl: ""
    property string activeView: "installed" // "installed" | "discover"
    property string discoverQuery: ""
    property var selectedCatalogPlugin: null
    property string selectedReadmeText: ""
    property bool selectedReadmeLoading: false

    function parseReadmeBlocks(md) {
        if (!md) return [];
        const lines = String(md).split(/\r?\n/);
        const blocks = [];
        let mdBuf = [];
        let codeBuf = [];
        let inCode = false;
        const flushMd = () => {
            const joined = mdBuf.join("\n").trim();
            if (joined.length > 0) blocks.push({ kind: "html", content: root.renderReadmeHtml(joined) });
            mdBuf = [];
        };
        for (let i = 0; i < lines.length; i++) {
            const raw = lines[i];
            if (raw.trim().startsWith("```")) {
                if (!inCode) {
                    flushMd();
                    inCode = true;
                    codeBuf = [];
                } else {
                    inCode = false;
                    blocks.push({ kind: "code", content: codeBuf.join("\n") });
                    codeBuf = [];
                }
                continue;
            }
            if (inCode) codeBuf.push(raw);
            else mdBuf.push(raw);
        }
        if (inCode && codeBuf.length > 0) blocks.push({ kind: "code", content: codeBuf.join("\n") });
        else flushMd();
        return blocks;
    }

    readonly property var selectedReadmeBlocks: parseReadmeBlocks(selectedReadmeText)

    function renderReadmeHtml(md) {
        if (!md) return "";
        const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
        const codeBg = String(Theme.surfaceContainerHigh);
        const codeFg = String(Theme.primary);
        const linkFg = String(Theme.primary);
        const ruleCol = String(Theme.alpha(Theme.outlineVariant, 0.45));
        const inlineFmt = (s) => esc(s)
            .replace(/`([^`]+)`/g, "<span style=\"font-family:'" + Theme.fontMono + "',monospace;color:" + codeFg + ";font-weight:500;\">$1</span>")
            .replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>")
            .replace(/\*([^*]+)\*/g, "<i>$1</i>")
            .replace(/\[([^\]]+)\]\((https?:\/\/[^)]+)\)/g, "<a href=\"$2\" style=\"color:" + linkFg + ";text-decoration:none;\">$1</a>");

        const lines = String(md).split(/\r?\n/);
        let out = "";
        let inList = false;
        let inCode = false;
        let codeBuf = [];
        for (let i = 0; i < lines.length; i++) {
            const raw = lines[i];
            if (raw.trim().startsWith("```")) {
                if (inList) { out += "</ul>"; inList = false; }
                if (!inCode) {
                    inCode = true;
                    codeBuf = [];
                } else {
                    inCode = false;
                    out += "<pre style=\"font-family:'" + Theme.fontMono + "',monospace;background-color:" + codeBg + ";padding:8px;margin:8px 0;\">" + esc(codeBuf.join("\n")) + "</pre>";
                }
                continue;
            }
            if (inCode) { codeBuf.push(raw); continue; }
            const t = raw.trim();
            if (t.length === 0) {
                if (inList) { out += "</ul>"; inList = false; }
                continue;
            }
            const h = t.match(/^(#{1,3})\s+(.*)$/);
            if (h) {
                if (inList) { out += "</ul>"; inList = false; }
                const lvl = h[1].length;
                const sz = lvl === 1 ? 18 : (lvl === 2 ? 15 : 13);
                const border = lvl <= 2 ? ("border-bottom:1px solid " + ruleCol + ";padding-bottom:4px;") : "";
                out += "<p style=\"font-size:" + sz + "px;font-weight:600;margin-top:12px;margin-bottom:6px;" + border + "\">" + inlineFmt(h[2]) + "</p>";
                continue;
            }
            const li = t.match(/^[-*]\s+(.*)$/);
            if (li) {
                if (!inList) { out += "<ul style=\"margin-top:4px;margin-bottom:8px;\">"; inList = true; }
                out += "<li style=\"margin-bottom:4px;\">" + inlineFmt(li[1]) + "</li>";
                continue;
            }
            if (inList) { out += "</ul>"; inList = false; }
            out += "<p style=\"margin-top:4px;margin-bottom:8px;line-height:140%;\">" + inlineFmt(t) + "</p>";
        }
        if (inList) out += "</ul>";
        return out;
    }

    function openCatalogDetail(item) {
        selectedCatalogPlugin = item;
        selectedReadmeText = "";
        const url = item ? String(item.readmeUrl || "") : "";
        if (url.length === 0) {
            selectedReadmeLoading = false;
            return;
        }
        selectedReadmeLoading = true;
        const xhr = new XMLHttpRequest();
        xhr.onreadystatechange = function() {
            if (xhr.readyState === XMLHttpRequest.DONE) {
                if (root.selectedCatalogPlugin && String(root.selectedCatalogPlugin.id || "") === String(item.id || "")) {
                    root.selectedReadmeLoading = false;
                    root.selectedReadmeText = (xhr.status >= 200 && xhr.status < 300) ? String(xhr.responseText || "") : "";
                }
            }
        };
        xhr.open("GET", url);
        xhr.send();
    }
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
    readonly property var settingsPlugins: {
        const out = [];
        for (let i = 0; i < pluginList.length; i++) {
            const p = pluginList[i];
            if (p && p.status === "ok" && String(p.settingsUrl || "").length > 0) {
                out.push(p);
            }
        }
        return out;
    }
    readonly property var subTabs: {
        const list = [
            { id: "installed", label: "Installed (" + root.pluginList.length + ")" },
            { id: "discover", label: "Discover (" + root.catalogItems.length + ")" }
        ];
        for (let i = 0; i < settingsPlugins.length; i++) {
            const p = settingsPlugins[i];
            list.push({
                id: "plugin:" + String(p.id),
                label: String(p.name || p.id),
                pluginId: String(p.id)
            });
        }
        return list;
    }

    property string _subTabsSig: ""
    property var subTabsModel: []

    function _syncSubTabsModel() {
        const list = subTabs;
        const sig = list.map(t => t.id + "\x1f" + t.label).join("\x1e");
        if (sig !== _subTabsSig) {
            _subTabsSig = sig;
            subTabsModel = list;
        }
    }

    onSubTabsChanged: _syncSubTabsModel()

    function openPluginSubTab(pluginId) {
        const pid = String(pluginId || "");
        if (!pid) return;
        activeView = "plugin:" + pid;
    }

    onSettingsPluginsChanged: {
        if (activeView.startsWith("plugin:")) {
            const pid = activeView.slice(7);
            const found = settingsPlugins.some(p => String(p.id || "") === pid);
            if (!found) activeView = "installed";
        }
    }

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
            spacing: 2
            Text { text: "Plugins"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 22; font.weight: Font.DemiBold }
            Text { text: "Manage extensions in ~/.config/expd/plugins/"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
        }

        Item { Layout.fillWidth: true }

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

    // Master feature toggle
    SettingCard {
        id: pluginsMasterCard
        readonly property bool featureOn: !Core.config || Core.config.featurePlugins !== false
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { text: "Enable Plugins"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
                Text { text: pluginsMasterCard.featureOn ? "Plugin runners, hot-reload watcher, and slots are active" : "All plugin runners are stopped (your enabled list is kept)"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            TogglePill {
                checked: pluginsMasterCard.featureOn
                onToggled: Core.dispatch("features.set", { id: "plugins", enabled: !pluginsMasterCard.featureOn })
            }
        }
    }

    // Installed, Discover, and per-plugin settings sub-tabs (matching Umbriel sub-tab strip)
    RowLayout {
        Layout.fillWidth: true
        spacing: 8

        Flow {
            Layout.fillWidth: true
            spacing: 8

            Repeater {
                model: root.subTabsModel
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool selected: root.activeView === modelData.id
                    height: 30
                    width: tabTxt.implicitWidth + 24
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
        }

        Rectangle {
            visible: root.activeView === "discover"
            Layout.preferredHeight: 30
            Layout.preferredWidth: catMgrTxt.implicitWidth + 20
            radius: 15
            color: root.showCatalogManager ? Theme.primaryContainer : (catMgrMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
            Text {
                id: catMgrTxt
                anchors.centerIn: parent
                text: "Catalogs (" + root.catalogRegistries.length + ")"
                color: root.showCatalogManager ? Theme.fgPrimaryContainer : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
            MouseArea {
                id: catMgrMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.showCatalogManager = !root.showCatalogManager
            }
        }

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

        // Catalog / Repository manager
        SettingCard {
            visible: root.showCatalogManager

            Text {
                text: "Plugin Catalogs"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }

            Repeater {
                model: root.catalogRegistries
                delegate: RowLayout {
                    required property var modelData
                    readonly property string regUrl: String(modelData || "")
                    readonly property bool isOfficial: regUrl === root.officialCatalogUrl
                    Layout.fillWidth: true
                    spacing: 8

                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideMiddle
                        text: regUrl
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                    }

                    Rectangle {
                        visible: isOfficial
                        Layout.preferredHeight: 20
                        Layout.preferredWidth: pinTxt.implicitWidth + 12
                        radius: 10
                        color: Theme.alpha(Theme.primary, 0.16)
                        Text {
                            id: pinTxt
                            anchors.centerIn: parent
                            text: "Pinned"
                            color: Theme.primary
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                        }
                    }

                    Rectangle {
                        visible: !isOfficial
                        Layout.preferredHeight: 24
                        Layout.preferredWidth: rmRegTxt.implicitWidth + 14
                        radius: 12
                        color: rmRegMouse.containsMouse ? Theme.errorContainer : Theme.surfaceContainerHigh
                        Text {
                            id: rmRegTxt
                            anchors.centerIn: parent
                            text: "Remove"
                            color: rmRegMouse.containsMouse ? Theme.fgErrorContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.Medium
                        }
                        MouseArea {
                            id: rmRegMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Core.dispatch("plugin.catalog.removeRegistry", { url: regUrl })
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
                    color: Theme.surfaceContainerHigh
                    border.width: 1
                    border.color: addRegInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)

                    TextInput {
                        id: addRegInput
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        verticalAlignment: Text.AlignVCenter
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                        clip: true
                        text: root.newCatalogUrl
                        onTextChanged: root.newCatalogUrl = text
                        onAccepted: {
                            if (root.newCatalogUrl.trim().length > 0) {
                                Core.dispatch("plugin.catalog.addRegistry", { url: root.newCatalogUrl.trim() });
                                root.newCatalogUrl = "";
                            }
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: addRegInput.text.length === 0
                            text: "https://github.com/<user>/<repo> (or any Git repo URL)"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }
                    }
                }

                Rectangle {
                    Layout.preferredHeight: 32
                    Layout.preferredWidth: addRegTxt.implicitWidth + 20
                    radius: 16
                    color: addRegMouse.containsMouse ? Theme.primary : Theme.primaryContainer
                    Text {
                        id: addRegTxt
                        anchors.centerIn: parent
                        text: "Add"
                        color: addRegMouse.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: addRegMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (root.newCatalogUrl.trim().length > 0) {
                                Core.dispatch("plugin.catalog.addRegistry", { url: root.newCatalogUrl.trim() });
                                root.newCatalogUrl = "";
                            }
                        }
                    }
                }
            }
        }

        // Detail view when a catalog plugin card is clicked
        ColumnLayout {
            visible: root.selectedCatalogPlugin !== null
            Layout.fillWidth: true
            spacing: 12
            readonly property var item: root.selectedCatalogPlugin || ({})
            readonly property string iconUrl: String(item.iconUrl || "")
            readonly property bool iconTint: item.iconTint !== false
            readonly property bool installed: Boolean(item.installed)
            readonly property bool updateAvailable: Boolean(item.updateAvailable)
            readonly property bool compatible: item.compatible !== false

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Rectangle {
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: backTxt.implicitWidth + 20
                    radius: 15
                    color: backMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Text {
                        id: backTxt
                        anchors.centerIn: parent
                        text: "← Back"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }
                    MouseArea {
                        id: backMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.selectedCatalogPlugin = null
                    }
                }

                Item { Layout.fillWidth: true }

                Rectangle {
                    visible: String(parent.parent.item.homepage || "").length > 0
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: hpTxt.implicitWidth + 20
                    radius: 15
                    color: hpMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Text {
                        id: hpTxt
                        anchors.centerIn: parent
                        text: "Homepage ↗"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                    MouseArea {
                        id: hpMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("plugin.openUrl", { url: String(parent.parent.parent.item.homepage || "") })
                    }
                }

                Rectangle {
                    Layout.preferredHeight: 30
                    Layout.preferredWidth: detActTxt.implicitWidth + 22
                    radius: 15
                    opacity: parent.parent.compatible ? 1.0 : 0.45
                    color: parent.parent.installed && !parent.parent.updateAvailable
                        ? Theme.surfaceContainerHigh
                        : (detActMouse.containsMouse ? Theme.primary : Theme.primaryContainer)
                    Text {
                        id: detActTxt
                        anchors.centerIn: parent
                        text: !parent.parent.parent.compatible
                            ? "API v" + String(parent.parent.parent.item.pluginApiMinver || "?")
                            : (parent.parent.parent.updateAvailable ? "Update" : (parent.parent.parent.installed ? "Remove" : "Install"))
                        color: parent.parent.parent.installed && !parent.parent.parent.updateAvailable
                            ? Theme.fgSurface
                            : (detActMouse.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer)
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: detActMouse
                        anchors.fill: parent
                        enabled: parent.parent.parent.compatible
                        hoverEnabled: true
                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            const it = parent.parent.parent.item;
                            if (parent.parent.parent.installed && !parent.parent.parent.updateAvailable) {
                                Core.dispatch("plugin.catalog.remove", { pluginId: String(it.id || "") });
                            } else {
                                Core.dispatch("plugin.catalog.install", { pluginId: String(it.id || "") });
                            }
                        }
                    }
                }
            }

            SettingCard {
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    Rectangle {
                        visible: parent.parent.parent.parent.iconUrl.length > 0
                        Layout.preferredWidth: 44
                        Layout.preferredHeight: 44
                        radius: 12
                        color: Theme.surfaceContainerHigh

                        Image {
                            id: detIconImg
                            anchors.centerIn: parent
                            width: 26
                            height: 26
                            visible: parent.parent.parent.parent.parent.iconUrl.startsWith("file://") && !(parent.parent.parent.parent.parent.iconTint && parent.parent.parent.parent.parent.iconUrl.toLowerCase().endsWith(".svg"))
                            source: parent.parent.parent.parent.parent.iconUrl.startsWith("file://") ? parent.parent.parent.parent.parent.iconUrl : ""
                            sourceSize.width: 52
                            sourceSize.height: 52
                            fillMode: Image.PreserveAspectFit
                        }

                        MultiEffect {
                            anchors.fill: detIconImg
                            source: detIconImg
                            visible: parent.parent.parent.parent.parent.iconUrl.startsWith("file://") && parent.parent.parent.parent.parent.iconTint && parent.parent.parent.parent.parent.iconUrl.toLowerCase().endsWith(".svg")
                            colorization: 1.0
                            colorizationColor: Theme.fgSurface
                            brightness: 1.0
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3
                        RowLayout {
                            spacing: 8
                            Text {
                                text: String(root.selectedCatalogPlugin ? (root.selectedCatalogPlugin.name || root.selectedCatalogPlugin.id || "") : "")
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 17
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: root.selectedCatalogPlugin ? ("v" + String(root.selectedCatalogPlugin.version || "")) : ""
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 12
                            }
                        }
                        Text {
                            text: {
                                const it = root.selectedCatalogPlugin;
                                if (!it) return "";
                                const bits = [String(it.id || "")];
                                if (it.author) bits.push("by " + String(it.author));
                                if (it.license) bits.push(String(it.license));
                                return bits.join("  •  ");
                            }
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }
                    }
                }

                Image {
                    visible: root.selectedCatalogPlugin && String(root.selectedCatalogPlugin.previewUrl || "").startsWith("file://")
                    Layout.fillWidth: true
                    Layout.maximumHeight: 220
                    source: (root.selectedCatalogPlugin && String(root.selectedCatalogPlugin.previewUrl || "").startsWith("file://")) ? String(root.selectedCatalogPlugin.previewUrl) : ""
                    fillMode: Image.PreserveAspectFit
                }

                Flow {
                    Layout.fillWidth: true
                    spacing: 6
                    visible: root.selectedCatalogPlugin !== null

                    Repeater {
                        model: (root.selectedCatalogPlugin && root.selectedCatalogPlugin.slots) ? root.selectedCatalogPlugin.slots : []
                        delegate: Rectangle {
                            required property var modelData
                            height: 22
                            width: slTxt.implicitWidth + 14
                            radius: 11
                            color: Theme.primaryContainer
                            Text {
                                id: slTxt
                                anchors.centerIn: parent
                                text: "slot: " + String(modelData)
                                color: Theme.fgPrimaryContainer
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                            }
                        }
                    }

                    Repeater {
                        model: (root.selectedCatalogPlugin && root.selectedCatalogPlugin.requiresBins) ? root.selectedCatalogPlugin.requiresBins : []
                        delegate: Rectangle {
                            required property var modelData
                            height: 22
                            width: rbTxt.implicitWidth + 14
                            radius: 11
                            color: Theme.surfaceContainerHigh
                            Text {
                                id: rbTxt
                                anchors.centerIn: parent
                                text: "bin: " + String(modelData)
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                            }
                        }
                    }
                }

                Text {
                    visible: root.selectedReadmeLoading || root.selectedReadmeBlocks.length === 0
                    Layout.fillWidth: true
                    wrapMode: Text.WordWrap
                    text: root.selectedReadmeLoading
                        ? "Loading README…"
                        : String(root.selectedCatalogPlugin ? (root.selectedCatalogPlugin.description || "") : "")
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                }

                ColumnLayout {
                    visible: !root.selectedReadmeLoading && root.selectedReadmeBlocks.length > 0
                    Layout.fillWidth: true
                    spacing: 8

                    Repeater {
                        model: root.selectedReadmeBlocks
                        delegate: Item {
                            required property var modelData
                            Layout.fillWidth: true
                            implicitHeight: modelData.kind === "code" ? codeBox.implicitHeight : mdTxt.implicitHeight

                            Rectangle {
                                id: codeBox
                                visible: modelData.kind === "code"
                                anchors.left: parent.left
                                anchors.right: parent.right
                                radius: 10
                                color: Theme.surfaceContainerHigh
                                border.width: 1
                                border.color: Theme.alpha(Theme.outlineVariant, 0.35)
                                implicitHeight: codeTxt.implicitHeight + 20

                                Text {
                                    id: codeTxt
                                    anchors.fill: parent
                                    anchors.margins: 10
                                    wrapMode: Text.WrapAnywhere
                                    text: modelData.kind === "code" ? String(modelData.content || "") : ""
                                    color: Theme.fgSurface
                                    font.family: Theme.fontMono
                                    font.pixelSize: 12
                                }
                            }

                            Text {
                                id: mdTxt
                                visible: modelData.kind !== "code"
                                anchors.left: parent.left
                                anchors.right: parent.right
                                wrapMode: Text.WordWrap
                                textFormat: Text.RichText
                                text: modelData.kind !== "code" ? String(modelData.content || "") : ""
                                color: Theme.fgSurface
                                linkColor: Theme.primary
                                font.family: Theme.fontSans
                                font.pixelSize: 13
                                onLinkActivated: (link) => Core.dispatch("plugin.openUrl", { url: link })
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            visible: root.selectedCatalogPlugin === null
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
            visible: root.selectedCatalogPlugin === null && root.filteredCatalog.length === 0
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
                visible: root.selectedCatalogPlugin === null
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
                            brightness: 1.0
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        implicitHeight: dCardTextCol.implicitHeight

                        MouseArea {
                            anchors.fill: parent
                            z: 1
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.openCatalogDetail(dCard.modelData)
                        }

                        ColumnLayout {
                            id: dCardTextCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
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
                    }

                    Rectangle {
                        Layout.preferredHeight: 28
                        Layout.preferredWidth: viewTxt.implicitWidth + 16
                        radius: 14
                        color: viewMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Text {
                            id: viewTxt
                            anchors.centerIn: parent
                            text: "View"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.Medium
                        }

                        MouseArea {
                            id: viewMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.openCatalogDetail(dCard.modelData)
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

        ColumnLayout {
            Layout.fillWidth: true
            Layout.topMargin: 12
            Layout.bottomMargin: 12
            spacing: 10

            Rectangle {
                Layout.alignment: Qt.AlignHCenter
                Layout.preferredWidth: 44
                Layout.preferredHeight: 44
                radius: 22
                color: Theme.alpha(Theme.primary, 0.14)

                VectorIcon {
                    anchors.centerIn: parent
                    name: "plugin"
                    iconSize: 22
                    color: Theme.primary
                }
            }

            Text {
                Layout.alignment: Qt.AlignHCenter
                text: "No plugins installed yet"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 15
                font.weight: Font.DemiBold
            }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: 28
                Layout.rightMargin: 28
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: "Install community plugins in one click from Discover, or drop a plugin folder with plugin.toml into ~/.config/expd/plugins/."
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 12
            }

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 4
                spacing: 8

                Rectangle {
                    Layout.preferredHeight: 32
                    Layout.preferredWidth: browseBtnTxt.implicitWidth + 24
                    radius: 16
                    color: browseBtnMouse.containsMouse ? Theme.primary : Theme.primaryContainer
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Text {
                        id: browseBtnTxt
                        anchors.centerIn: parent
                        text: "Browse Discover"
                        color: browseBtnMouse.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }

                    MouseArea {
                        id: browseBtnMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.activeView = "discover";
                            if (root.catalogItems.length === 0) {
                                Core.dispatch("plugin.catalog.refresh", { force: false });
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.preferredHeight: 32
                    Layout.preferredWidth: emptyOpenTxt.implicitWidth + 22
                    radius: 16
                    color: emptyOpenMouse.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Text {
                        id: emptyOpenTxt
                        anchors.centerIn: parent
                        text: "Open plugins folder"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }

                    MouseArea {
                        id: emptyOpenMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: Core.dispatch("plugin.openDir", {})
                    }
                }
            }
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
            readonly property var qsTilesList: (modelData.qsTiles !== undefined && modelData.qsTiles !== null) ? modelData.qsTiles : []
            readonly property var capabilitiesList: (modelData.capabilities !== undefined && modelData.capabilities !== null) ? modelData.capabilities : []
            readonly property bool hasSettingsSlot: String(modelData.settingsUrl || "").length > 0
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
                        brightness: 1.0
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
                    visible: pCard.isHealthy && pCard.hasSettingsSlot
                    Layout.preferredHeight: 28
                    Layout.preferredWidth: pSetTxt.implicitWidth + 16
                    radius: 14
                    color: pSetMouse.containsMouse ? Theme.primary : Theme.primaryContainer
                    Text {
                        id: pSetTxt
                        anchors.centerIn: parent
                        text: "Settings"
                        color: pSetMouse.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: pSetMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.openPluginSubTab(pCard.pid)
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

            // Declared slot & capability chips
            Flow {
                Layout.fillWidth: true
                spacing: 6
                visible: pCard.barSlots.length > 0 || pCard.widgetSlots.length > 0 || pCard.qsTilesList.length > 0 || pCard.hasSettingsSlot || pCard.capabilitiesList.length > 0 || pCard.ipcList.length > 0

                Repeater {
                    model: pCard.capabilitiesList
                    delegate: Rectangle {
                        required property string modelData
                        height: 22
                        width: capTxt.implicitWidth + 14
                        radius: 11
                        color: Theme.alpha(Theme.primary, 0.16)
                        Text {
                            id: capTxt
                            anchors.centerIn: parent
                            text: "cap: " + modelData
                            color: Theme.primary
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                        }
                    }
                }

                Rectangle {
                    visible: pCard.hasSettingsSlot
                    height: 22
                    width: setChipTxt.implicitWidth + 14
                    radius: 11
                    color: Theme.surfaceContainerHigh
                    Text {
                        id: setChipTxt
                        anchors.centerIn: parent
                        text: "settings"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 10
                    }
                }

                Repeater {
                    model: pCard.qsTilesList
                    delegate: Rectangle {
                        required property var modelData
                        height: 22
                        width: qsChipTxt.implicitWidth + 14
                        radius: 11
                        color: Theme.surfaceContainerHigh
                        Text {
                            id: qsChipTxt
                            anchors.centerIn: parent
                            text: "qs: " + String(modelData.name || modelData.id || "")
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 10
                        }
                    }
                }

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

    PluginSettingsSlot {
        id: inlinePluginSettings
        Layout.fillWidth: true
        pluginId: root.activeView.startsWith("plugin:") ? root.activeView.slice(7) : ""
        active: root.visible && root.activeView.startsWith("plugin:")
    }
}
