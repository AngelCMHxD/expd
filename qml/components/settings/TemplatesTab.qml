import QtQuick
import QtQuick.Layouts
import "../../theme"

ColumnLayout {
    id: root
    spacing: 14

    signal openWallpapers()

    property string searchQuery: ""
    property string activeFilter: "all"
    property bool hideDividers: false

    readonly property var cfg: Core.config || ({})
    readonly property var enabledList: (cfg.enabledTemplates && cfg.enabledTemplates.length !== undefined) ? cfg.enabledTemplates : []
    readonly property var allItems: (Core.templates && Core.templates.items && Core.templates.items.length !== undefined) ? Core.templates.items : []

    function isEnabled(id) {
        for (let i = 0; i < enabledList.length; i++) {
            if (String(enabledList[i]) === String(id)) return true;
        }
        return false;
    }

    readonly property var filterTabs: {
        const cats = {};
        const arr = [];
        for (let i = 0; i < allItems.length; i++) {
            const c = String(allItems[i].category || "").trim().toLowerCase();
            if (c.length > 0 && c !== "community-templates" && c !== "noctalia-builtin" && !cats[c]) {
                cats[c] = true;
                arr.push(c);
            }
        }
        arr.sort();
        const tabs = [
            { id: "all", label: "All" },
            { id: "enabled", label: "Enabled (" + enabledList.length + ")" }
        ];
        for (let i = 0; i < arr.length; i++) {
            const c = arr[i];
            tabs.push({ id: c, label: c.charAt(0).toUpperCase() + c.slice(1) });
        }
        return tabs;
    }

    readonly property var filteredItems: {
        const q = searchQuery.trim().toLowerCase();
        const f = activeFilter;
        const out = [];
        for (let i = 0; i < allItems.length; i++) {
            const t = allItems[i];
            const id = String(t.id || "");
            const name = String(t.name || id);
            const cat = String(t.category || "").toLowerCase();
            const desc = String(t.description || "").toLowerCase();
            if (f === "enabled" && !isEnabled(id)) continue;
            if (f !== "all" && f !== "enabled" && cat !== f) continue;
            if (q.length > 0 && name.toLowerCase().indexOf(q) === -1 && id.toLowerCase().indexOf(q) === -1 && cat.indexOf(q) === -1 && desc.indexOf(q) === -1) {
                continue;
            }
            out.push(t);
        }
        return out;
    }

    onVisibleChanged: {
        if (visible && allItems.length === 0) {
            Core.dispatch("templates.list", {});
        }
    }
    Component.onCompleted: {
        if (visible) {
            Core.dispatch("templates.list", {});
        }
    }

    component TogglePill: Rectangle {
        id: tp
        property bool checked: false
        signal toggled()

        Layout.preferredWidth: 44
        Layout.preferredHeight: 24
        radius: 12
        color: checked ? Theme.primary : Theme.surfaceContainerHighest
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Rectangle {
            width: 18
            height: 18
            radius: 9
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
        Layout.fillWidth: true; radius: 18
        color: Theme.surfaceContainerLow
        border.width: 1; border.color: Theme.alpha(Theme.outlineVariant, 0.35)
        implicitHeight: col.implicitHeight + 28
        clip: true
        Behavior on implicitHeight { NumberAnimation { duration: 200; easing.type: Easing.OutCubic } }
        ColumnLayout { id: col; anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 14; spacing: 12 }
    }

    // Header
    ColumnLayout {
        spacing: 2
        Text { text: "Themes & Templates"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 22; font.weight: Font.DemiBold }
        Text { text: "Noctalia-compatible app templates, auto-applied on toggle and wallpaper change"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 12 }
    }

    // Master feature toggle
    SettingCard {
        id: tplMasterCard
        readonly property bool featureOn: !Core.config || Core.config.featureTemplates !== false
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text { text: "Enable Templates"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 13; font.weight: Font.DemiBold }
                Text { text: tplMasterCard.featureOn ? "Automatic app theme generation is active" : "Template generation is paused on theme/wallpaper changes"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 11 }
            }
            TogglePill {
                checked: tplMasterCard.featureOn
                onToggled: Core.dispatch("features.set", { id: "templates", enabled: !tplMasterCard.featureOn })
            }
        }
    }

    // Search bar
    Rectangle {
        readonly property bool ignoreGlobalSearch: true
        visible: !root.hideDividers
        Layout.fillWidth: true
        Layout.preferredHeight: 36
        radius: 18
        color: Theme.surfaceContainerHigh
        border.width: tplSearch.activeFocus ? 1.5 : 1
        border.color: tplSearch.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 10
            spacing: 8

            Text { text: "󰍉"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 14 }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                Text {
                    anchors.fill: parent
                    verticalAlignment: Text.AlignVCenter
                    visible: tplSearch.text.length === 0
                    text: "Search " + root.allItems.length + " templates…"
                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.72)
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }

                TextInput {
                    id: tplSearch
                    anchors.fill: parent
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    clip: true
                    onTextChanged: root.searchQuery = text
                }
            }

            Rectangle {
                visible: tplSearch.text.length > 0
                Layout.preferredWidth: 20
                Layout.preferredHeight: 20
                radius: 10
                color: clrM.containsMouse ? Theme.alpha(Theme.fgSurface, 0.14) : "transparent"
                Text { anchors.centerIn: parent; text: "×"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 13 }
                MouseArea { id: clrM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: tplSearch.text = "" }
            }
        }
    }

    // Category filter chips
    Flickable {
        readonly property bool ignoreGlobalSearch: true
        visible: !root.hideDividers
        Layout.fillWidth: true
        Layout.preferredHeight: 28
        contentWidth: chipRow.implicitWidth
        contentHeight: height
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Row {
            id: chipRow
            spacing: 6
            Repeater {
                model: root.filterTabs
                delegate: Rectangle {
                    required property var modelData
                    readonly property bool sel: root.activeFilter === modelData.id
                    height: 28
                    width: cTxt.implicitWidth + 18
                    radius: 14
                    color: sel ? Theme.primary : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Rectangle {
                        anchors.fill: parent; radius: parent.radius; visible: !sel
                        color: Theme.alpha(Theme.fgSurface, 0.08)
                        opacity: cM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }

                    Text {
                        id: cTxt
                        anchors.centerIn: parent
                        text: modelData.label
                        color: sel ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: sel ? Font.DemiBold : Font.Medium
                    }
                    MouseArea {
                        id: cM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.activeFilter = modelData.id
                    }
                }
            }
        }
    }

    // Empty state
    SettingCard {
        readonly property bool ignoreGlobalSearch: true
        visible: root.filteredItems.length === 0 && !root.hideDividers
        Text {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            text: root.allItems.length === 0
                ? "No templates found in ~/.local/state/expd/templates or ~/.config/expd/templates"
                : "No templates match your filter"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 12
            wrapMode: Text.WordWrap
        }
    }

    // Template list
    SettingCard {
        visible: root.filteredItems.length > 0

        Repeater {
            model: root.filteredItems
            delegate: ColumnLayout {
                required property var modelData
                required property int index
                readonly property string tplId: String(modelData.id || "")
                readonly property bool tplOn: root.isEnabled(tplId)

                Layout.fillWidth: true
                spacing: 10

                Rectangle {
                    visible: index > 0 && !root.hideDividers
                    Layout.fillWidth: true
                    Layout.preferredHeight: 1
                    color: Theme.alpha(Theme.outlineVariant, 0.28)
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 12

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        RowLayout {
                            spacing: 8
                            Text {
                                text: String(modelData.name || tplId)
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 13
                                font.weight: Font.Medium
                            }
                            Rectangle {
                                Layout.preferredHeight: 18
                                Layout.preferredWidth: catLabel.implicitWidth + 10
                                radius: 9
                                color: Theme.surfaceContainerHigh
                                Text {
                                    id: catLabel
                                    anchors.centerIn: parent
                                    text: String(modelData.category || "other")
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 9
                                }
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            visible: String(modelData.description || "").length > 0
                            text: String(modelData.description || "")
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                    }

                    Item { Layout.fillWidth: true }

                    TogglePill {
                        checked: tplOn
                        onToggled: Core.dispatch("templates.toggle", { id: tplId })
                    }
                }
            }
        }
    }
}
