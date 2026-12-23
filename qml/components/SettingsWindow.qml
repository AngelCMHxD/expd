import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import "../theme"
import "settings"

// Resizable in-process lazy Settings Window (created on demand by Shell.qml,
// destroyed + Core.trimHeap() on close so idle RAM stays near baseline).
Window {
    id: win

    property string activeTab: "general"
    property string searchQuery: ""
    readonly property bool searching: searchQuery.trim().length > 0
    signal closedDone()
    signal requestOpenOverlay(string name)
    signal requestOpenQsPage(string page)
    signal requestCapture(string mode)

    title: "expd Settings"
    width: 820
    height: 580
    minimumWidth: 640
    minimumHeight: 460
    color: Theme.surface
    visible: true

    onClosing: close => {
        close.accepted = false;
        win.closedDone();
    }

    readonly property bool hasCompositor: Boolean(Core.compositor && Core.compositor.available)
    readonly property string compositorLabel: (Core.compositor && Core.compositor.compositorName) ? String(Core.compositor.compositorName) : "Compositor"

    readonly property var tabs: {
        const list = [
            { id: "general", label: "General", icon: "settings" },
            { id: "appearance", label: "Appearance", icon: "themeSwitch" },
            { id: "barDock", label: "Bar & Dock", icon: "customize" },
            { id: "wallpapers", label: "Wallpapers", icon: "wallpaper" },
            { id: "templates", label: "Templates", icon: "brightness" },
            { id: "nightLight", label: "Night Light", icon: "moon" },
            { id: "screenshots", label: "Screenshots", icon: "apps" },
            { id: "power", label: "Power", icon: "powerProfile" }
        ];
        if (hasCompositor) {
            list.push({ id: "compositor", label: compositorLabel, icon: "customize" });
        }
        list.push({ id: "system", label: "System", icon: "sysmon" });
        return list;
    }

    readonly property var shellTabFallbackKeys: ({
        general:     "general clock 24 hour time launcher usage typography ui font mono font startup",
        appearance:  "appearance dark light mode theme polarity material 3 palette colors scheme visualizer spectrum fft bars media font",
        barDock:     "bar dock top bar mode auto hide popup floating height position",
        wallpapers:  "wallpapers wallpaper background image picker folder awww transitions",
        templates:   "templates noctalia themes apps chromium kitty hyprland colors",
        nightLight:  "night light temperature kelvin warmth blue light schedule sunset gamma",
        screenshots: "screenshots screenshot screen capture record video region format directory copy",
        power:       "power profile battery threshold idle timeout dim lock suspend sleep",
        system:      "system dependencies install optional awww wf-recorder goa gnome online accounts memory pss rss ram sysmon monitor diagnostics"
    })

    function collectSearchText(item) {
        if (!item) return "";
        const parts = [];
        function walk(node, depth) {
            if (!node || depth > 7) return;
            if (typeof node.title === "string" && node.title) parts.push(node.title);
            if (typeof node.label === "string" && node.label) parts.push(node.label);
            if (typeof node.subtitle === "string" && node.subtitle) parts.push(node.subtitle);
            if (typeof node.text === "string" && node.text && node.text.length > 1) parts.push(node.text);
            if (node.options && node.options.length !== undefined) {
                for (let j = 0; j < node.options.length; j++) {
                    const o = node.options[j];
                    if (typeof o === "string") parts.push(o);
                    else if (o && o.label) parts.push(o.label);
                }
            }
            const kids = node.children;
            if (kids && kids.length !== undefined) {
                for (let i = 0; i < kids.length; i++) walk(kids[i], depth + 1);
            }
        }
        walk(item, 0);
        return parts.join(" ");
    }

    function tabItemForId(tabId) {
        switch (tabId) {
            case "general": return tabGeneral;
            case "appearance": return tabAppearance;
            case "barDock": return tabBarDock;
            case "wallpapers": return tabWallpapers;
            case "templates": return tabTemplates;
            case "nightLight": return tabNightLight;
            case "screenshots": return tabScreenshots;
            case "power": return tabPower;
            case "system": return tabSystem;
            default: return null;
        }
    }

    property var _hiddenNodes: []
    property var _matchedTabIds: []
    property int _searchMatchCount: 0

    function _allShellTabs() {
        return [
            { id: "general",     item: tabGeneral },
            { id: "appearance",  item: tabAppearance },
            { id: "barDock",     item: tabBarDock },
            { id: "wallpapers",  item: tabWallpapers },
            { id: "templates",   item: tabTemplates },
            { id: "nightLight",  item: tabNightLight },
            { id: "screenshots", item: tabScreenshots },
            { id: "power",       item: tabPower },
            { id: "system",      item: tabSystem }
        ];
    }

    function _matchesText(text, tokens) {
        const hay = String(text || "").toLowerCase();
        for (let i = 0; i < tokens.length; i++) {
            if (tokens[i] && hay.indexOf(tokens[i]) === -1) return false;
        }
        return true;
    }

    function _restoreSearchVisibility() {
        for (let i = 0; i < _hiddenNodes.length; i++) {
            const node = _hiddenNodes[i];
            if (node) {
                node.visible = true;
            }
        }
        _hiddenNodes = [];
    }

    function _hideNode(node) {
        if (!node) return;
        for (let i = 0; i < _hiddenNodes.length; i++) {
            if (_hiddenNodes[i] === node) return;
        }
        _hiddenNodes.push(node);
        node.visible = false;
    }

    function _applyShellSearch() {
        _restoreSearchVisibility();
        const q = searchQuery.trim().toLowerCase();
        if (!q) {
            _matchedTabIds = [];
            _searchMatchCount = 0;
            return;
        }
        const tokens = q.split(/\s+/).filter(t => t.length > 0);
        const tabs = _allShellTabs();
        const matchedIds = [];

        for (let t = 0; t < tabs.length; t++) {
            const tab = tabs[t].item;
            if (!tab || !tab.children) continue;
            let tabHasMatch = false;

            const kids = tab.children;
            for (let i = 0; i < kids.length; i++) {
                const child = kids[i];
                if (!child) continue;
                // Skip tab's own header (first ColumnLayout)
                if (i === 0 && child.children && child.radius === undefined) continue;

                // Card detection: Rectangle with a ColumnLayout child
                const isCard = (child.radius !== undefined && child.children && child.children.length > 0 && child.children[0].children !== undefined);
                if (isCard) {
                    const col = child.children[0];
                    const rows = col.children || [];
                    let cardHasRowMatch = false;
                    let cardTitle = "";
                    const actualRows = [];

                    for (let r = 0; r < rows.length; r++) {
                        const row = rows[r];
                        if (!row) continue;
                        // Hairline divider
                        const isDivider = (row.height !== undefined && row.height <= 2 && row.radius === undefined && row.children && row.children.length === 0);
                        if (isDivider) {
                            _hideNode(row);
                            continue;
                        }
                        // Plain Text heading inside card
                        if (typeof row.text === "string" && row.text.length > 0 && (!row.children || row.children.length === 0)) {
                            cardTitle += " " + row.text;
                            continue;
                        }
                        actualRows.push(row);
                        const rowText = collectSearchText(row) + " " + cardTitle;
                        if (_matchesText(rowText, tokens)) {
                            cardHasRowMatch = true;
                        } else {
                            _hideNode(row);
                        }
                    }

                    if (!cardHasRowMatch && actualRows.length > 0 && _matchesText(cardTitle, tokens)) {
                        // Query matched the card title itself -> keep its rows visible
                        for (let r = 0; r < actualRows.length; r++) {
                            const idx = _hiddenNodes.indexOf(actualRows[r]);
                            if (idx !== -1) _hiddenNodes.splice(idx, 1);
                            actualRows[r].visible = true;
                        }
                        cardHasRowMatch = true;
                    }

                    if (cardHasRowMatch) {
                        tabHasMatch = true;
                    } else {
                        _hideNode(child);
                    }
                } else {
                    const childHit = _matchesText(collectSearchText(child), tokens);
                    if (!childHit) {
                        _hideNode(child);
                    }
                }
            }

            if (tabHasMatch) {
                matchedIds.push(tabs[t].id);
            }
        }
        _matchedTabIds = matchedIds;
        _searchMatchCount = matchedIds.length;
    }

    onSearchQueryChanged: Qt.callLater(_applyShellSearch)

    function tabMatchesQuery(tabId) {
        if (!searching) return false;
        const item = tabItemForId(tabId);
        return item ? item.visible : false;
    }

    readonly property int matchingTabCount: _searchMatchCount

    readonly property int activeTabIndex: {
        for (let i = 0; i < tabs.length; i++) {
            if (tabs[i].id === activeTab) return i;
        }
        return 0;
    }

    function selectTab(tabId) {
        if (sidebarSearchInput && sidebarSearchInput.text.length > 0) {
            sidebarSearchInput.text = "";
            searchQuery = "";
            _restoreSearchVisibility();
        }
        let id = String(tabId || "general");
        const low = id.toLowerCase();
        if (low === "bardock" || low === "dock" || low === "bar") id = "barDock";
        else if (low === "nightlight" || low === "night") id = "nightLight";
        else if (low === "screenshot" || low === "screenshots") id = "screenshots";
        else if (low === "template" || low === "templates") id = "templates";
        else if (low === "umbriel" || low === "compositor") id = "compositor";
        if (id === activeTab) return;
        activeTab = id;
        pageFade.restart();
    }

    Item {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: {
            if (win.searching) {
                sidebarSearchInput.text = "";
                return;
            }
            if (win.activeTab === "compositor" && compositorTab.recordingKeys) return;
            if (win.activeTab === "compositor" && compositorTab.searching) {
                compositorTab.clearSearch();
                return;
            }
            win.closedDone();
        }

        RowLayout {
            anchors.fill: parent
            spacing: 0

            // ── Left Sidebar ──
            Rectangle {
                Layout.fillHeight: true
                Layout.preferredWidth: 210
                color: Theme.surfaceContainerLow

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 6

                    // App title header
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: 6
                        Layout.bottomMargin: 10
                        spacing: 10

                        Rectangle {
                            Layout.preferredWidth: 32
                            Layout.preferredHeight: 32
                            radius: 10
                            color: Theme.primaryContainer

                            VectorIcon {
                                anchors.centerIn: parent
                                name: "settings"
                                iconSize: 17
                                color: Theme.fgPrimaryContainer
                            }
                        }

                        ColumnLayout {
                            spacing: 0
                            Text {
                                text: "Expressive"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 14
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: "Shell v2"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                        }
                    }

                    // Independent shell settings search (does not touch Umbriel search)
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        Layout.bottomMargin: 4
                        radius: 17
                        color: Theme.surfaceContainerHigh
                        border.width: sidebarSearchInput.activeFocus ? 1.5 : 1
                        border.color: sidebarSearchInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)
                        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 6

                            Text {
                                text: "󰍉"
                                color: sidebarSearchInput.activeFocus ? Theme.primary : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 12
                            }

                            Item {
                                Layout.fillWidth: true
                                Layout.fillHeight: true

                                Text {
                                    anchors.fill: parent
                                    verticalAlignment: Text.AlignVCenter
                                    visible: sidebarSearchInput.text.length === 0
                                    text: "Search settings…"
                                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.72)
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                }

                                TextInput {
                                    id: sidebarSearchInput
                                    anchors.fill: parent
                                    verticalAlignment: TextInput.AlignVCenter
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    selectByMouse: true
                                    clip: true
                                    onTextChanged: win.searchQuery = text
                                    Keys.onEscapePressed: event => {
                                        if (text.length > 0) {
                                            text = "";
                                            event.accepted = true;
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                visible: sidebarSearchInput.text.length > 0
                                Layout.preferredWidth: 18
                                Layout.preferredHeight: 18
                                radius: 9
                                color: clrSideM.containsMouse ? Theme.alpha(Theme.fgSurface, 0.14) : "transparent"
                                Text { anchors.centerIn: parent; text: "×"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
                                MouseArea {
                                    id: clrSideM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        sidebarSearchInput.text = "";
                                        sidebarSearchInput.forceActiveFocus();
                                    }
                                }
                            }
                        }
                    }

                    // Sidebar nav items with spring-gliding active pill
                    Item {
                        Layout.fillWidth: true
                        implicitHeight: win.tabs.length * 44 - 6

                        Rectangle {
                            id: activeNavPill
                            z: 0
                            visible: !win.searching
                            width: parent.width
                            height: 38
                            radius: 19
                            color: Theme.primaryContainer
                            y: win.activeTabIndex * 44

                            Behavior on y {
                                SpringAnimation {
                                    spring: Motion.popSpring
                                    damping: Motion.popDamping
                                    epsilon: 0.4
                                }
                            }
                        }

                        Column {
                            z: 1
                            anchors.fill: parent
                            spacing: 6

                            Repeater {
                                model: win.tabs

                                delegate: Rectangle {
                                    id: navBtn
                                    required property var modelData
                                    readonly property bool selected: !win.searching && win.activeTab === modelData.id

                                    width: parent.width
                                    height: 38
                                    radius: 19
                                    color: "transparent"
                                    scale: navM.pressed ? 0.96 : 1.0

                                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                                    // Subtle hover tint (only when unselected; fades via opacity so it never flashes black)
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: parent.radius
                                        visible: !navBtn.selected
                                        color: Theme.alpha(Theme.fgSurface, 0.08)
                                        opacity: navM.containsMouse ? 1.0 : 0.0
                                        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
                                    }

                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 12
                                        anchors.rightMargin: 12
                                        spacing: 10

                                        VectorIcon {
                                            name: navBtn.modelData.icon
                                            iconSize: 16
                                            color: navBtn.selected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                        }

                                        Text {
                                            Layout.fillWidth: true
                                            text: navBtn.modelData.label
                                            color: navBtn.selected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                            font.family: Theme.fontSans
                                            font.pixelSize: 12
                                            font.weight: navBtn.selected ? Font.DemiBold : Font.Medium
                                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                                        }
                                    }

                                    MouseArea {
                                        id: navM
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: win.selectTab(navBtn.modelData.id)
                                    }
                                }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }

                    // Live memory pill at bottom of sidebar
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        radius: 12
                        color: Theme.surfaceContainerHigh

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 6

                            Text {
                                text: "PSS"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                readonly property real pss: (Core.stats && Core.stats.pss !== undefined) ? Number(Core.stats.pss) : 0
                                text: pss > 0 ? (pss.toFixed(1) + " MiB") : "…"
                                color: Theme.primary
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }
                    }
                }
            }

            // Hairline divider
            Rectangle {
                Layout.fillHeight: true
                Layout.preferredWidth: 1
                color: Theme.alpha(Theme.outlineVariant, 0.45)
            }

            // ── Right Content Pane ──
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                ParallelAnimation {
                    id: pageFade
                    NumberAnimation { target: pageSlide; property: "y"; from: 10; to: 0; duration: 180; easing.type: Easing.OutCubic }
                    NumberAnimation { target: pageScroll; property: "opacity"; from: 0.25; to: 1.0; duration: 150; easing.type: Easing.OutQuad }
                }

                ScrollView {
                    id: pageScroll
                    anchors.fill: parent
                    contentWidth: availableWidth
                    clip: true
                    transform: Translate { id: pageSlide; y: 0 }

                    Binding {
                        target: pageScroll.contentItem
                        property: "interactive"
                        value: !(win.activeTab === "compositor" && compositorTab.draggingMonitor)
                    }

                    Item {
                        width: pageScroll.availableWidth
                        implicitHeight: tabHost.implicitHeight + 48

                        ColumnLayout {
                            id: tabHost
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 24
                            spacing: win.searching ? 28 : 16

                            // Header shown on right pane when sidebar search switches to "All" results mode
                            RowLayout {
                                visible: win.searching
                                Layout.fillWidth: true
                                spacing: 10

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2
                                    Text {
                                        text: "All results"
                                        color: Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 22
                                        font.weight: Font.DemiBold
                                    }
                                    Text {
                                        text: win.matchingTabCount > 0
                                            ? ("Showing " + win.matchingTabCount + " matching section(s) for \"" + win.searchQuery.trim() + "\"")
                                            : ("No shell settings matching \"" + win.searchQuery.trim() + "\"")
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                    }
                                }

                                Item { Layout.fillWidth: true }

                                Rectangle {
                                    Layout.preferredWidth: clearAllTxt.implicitWidth + 22
                                    Layout.preferredHeight: 30
                                    radius: 15
                                    color: Theme.surfaceContainerHigh
                                    Text {
                                        id: clearAllTxt
                                        anchors.centerIn: parent
                                        text: "Clear"
                                        color: Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 11
                                        font.weight: Font.Medium
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: sidebarSearchInput.text = ""
                                    }
                                }
                            }

                            GeneralTab {
                                id: tabGeneral
                                visible: win.searching ? (win._matchedTabIds.indexOf("general") !== -1) : (win.activeTab === "general")
                                Layout.fillWidth: true
                            }

                            AppearanceTab {
                                id: tabAppearance
                                visible: win.searching ? (win._matchedTabIds.indexOf("appearance") !== -1) : (win.activeTab === "appearance")
                                Layout.fillWidth: true
                            }

                            BarDockTab {
                                id: tabBarDock
                                visible: win.searching ? (win._matchedTabIds.indexOf("barDock") !== -1) : (win.activeTab === "barDock")
                                Layout.fillWidth: true
                            }

                            WallpapersTab {
                                id: tabWallpapers
                                visible: win.searching ? (win._matchedTabIds.indexOf("wallpapers") !== -1) : (win.activeTab === "wallpapers")
                                Layout.fillWidth: true
                                onOpenPicker: win.requestOpenOverlay("wallpapers")
                            }

                            TemplatesTab {
                                id: tabTemplates
                                visible: win.searching ? (win._matchedTabIds.indexOf("templates") !== -1) : (win.activeTab === "templates")
                                Layout.fillWidth: true
                                onOpenWallpapers: win.requestOpenOverlay("wallpapers")
                            }

                            NightLightTab {
                                id: tabNightLight
                                visible: win.searching ? (win._matchedTabIds.indexOf("nightLight") !== -1) : (win.activeTab === "nightLight")
                                Layout.fillWidth: true
                            }

                            ScreenshotsTab {
                                id: tabScreenshots
                                visible: win.searching ? (win._matchedTabIds.indexOf("screenshots") !== -1) : (win.activeTab === "screenshots")
                                Layout.fillWidth: true
                                onStartCapture: mode => win.requestCapture(mode)
                            }

                            PowerTab {
                                id: tabPower
                                visible: win.searching ? (win._matchedTabIds.indexOf("power") !== -1) : (win.activeTab === "power")
                                Layout.fillWidth: true
                            }

                            CompositorTab {
                                id: compositorTab
                                visible: !win.searching && win.activeTab === "compositor"
                                Layout.fillWidth: true
                            }

                            SystemTab {
                                id: tabSystem
                                visible: win.searching ? (win._matchedTabIds.indexOf("system") !== -1) : (win.activeTab === "system")
                                Layout.fillWidth: true
                                onOpenSysMon: win.requestOpenQsPage("sysmon")
                            }

                            Rectangle {
                                visible: win.searching && win.matchingTabCount === 0
                                Layout.fillWidth: true
                                Layout.preferredHeight: 120
                                radius: 18
                                color: Theme.surfaceContainerLow
                                border.width: 1
                                border.color: Theme.alpha(Theme.outlineVariant, 0.35)
                                Column {
                                    anchors.centerIn: parent
                                    spacing: 6
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: "󰍉"
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 22
                                    }
                                    Text {
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: "No matching settings found"
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
