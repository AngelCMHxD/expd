import Quickshell
import Quickshell.Widgets
import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

ColumnLayout {
    id: templatesPage
    Layout.fillWidth: true
    spacing: 10

    property string searchQuery: ""
    property string activeFilter: "all" // "all" | "enabled" | category name

    readonly property var filterTabs: {
        const cats = new Set();
        const all = ShellState.availableTemplates || [];
        for (let i = 0; i < all.length; i++) {
            const c = String(all[i].category || "").toLowerCase();
            if (c && c !== "community-templates" && c !== "noctalia-builtin") cats.add(c);
        }
        const tabs = [
            { id: "all", label: "All" },
            { id: "enabled", label: "Enabled (" + ShellState.enabledTemplates.length + ")" }
        ];
        const sorted = Array.from(cats).sort();
        for (let i = 0; i < sorted.length; i++) {
            const c = sorted[i];
            tabs.push({ id: c, label: c.charAt(0).toUpperCase() + c.slice(1) });
        }
        return tabs;
    }

    readonly property var filteredTemplates: {
        const q = searchQuery.trim().toLowerCase();
        const f = activeFilter;
        const all = ShellState.availableTemplates || [];
        return all.filter(t => {
            if (f === "enabled" && ShellState.enabledTemplates.indexOf(t.id) === -1) return false;
            if (f !== "all" && f !== "enabled" && String(t.category || "").toLowerCase() !== f) return false;
            if (q.length === 0) return true;
            return t.name.toLowerCase().indexOf(q) !== -1
                || t.id.toLowerCase().indexOf(q) !== -1
                || t.category.toLowerCase().indexOf(q) !== -1;
        });
    }

    // Search bar with clear button
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 36
        radius: 18
        color: Theme.surfaceContainerHigh
        border.width: tplSearchInput.activeFocus ? 1.5 : 1
        border.color: tplSearchInput.activeFocus ? Theme.primary : Theme.glassBorder

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 10
            spacing: 8

            Text { text: "󰍉"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 14 }

            TextInput {
                id: tplSearchInput
                Layout.fillWidth: true
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 12
                clip: true
                onTextChanged: templatesPage.searchQuery = text

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: tplSearchInput.text.length === 0
                    text: "Search " + ShellState.availableTemplates.length + " templates..."
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }
            }

            Rectangle {
                visible: tplSearchInput.text.length > 0
                Layout.preferredWidth: 20
                Layout.preferredHeight: 20
                radius: 10
                color: clrTplM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                Text { anchors.centerIn: parent; text: "󰅖"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 11 }
                MouseArea {
                    id: clrTplM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: tplSearchInput.text = ""
                }
            }
        }
    }

    // Horizontal scrollable filter chips (All | Enabled | Categories)
    Flickable {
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
                model: templatesPage.filterTabs

                delegate: Rectangle {
                    required property var modelData
                    readonly property bool selected: templatesPage.activeFilter === modelData.id
                    height: 28
                    width: chipTxt.implicitWidth + 18
                    radius: 14
                    color: selected
                        ? Theme.primary
                        : (chipM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    Text {
                        id: chipTxt
                        anchors.centerIn: parent
                        text: modelData.label
                        color: selected ? Theme.fgPrimary : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: selected ? Font.DemiBold : Font.Medium
                    }

                    MouseArea {
                        id: chipM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            templatesPage.activeFilter = modelData.id;
                            tplFlick.contentY = 0;
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        visible: templatesPage.filteredTemplates.length === 0
        Layout.fillWidth: true
        Layout.preferredHeight: 68
        radius: Theme.radiusLarge
        color: Theme.surfaceContainerHigh
        Text {
            anchors.centerIn: parent
            text: templatesPage.activeFilter === "enabled" ? "No templates enabled yet" : "No matching templates"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
        }
    }

    // Incremental ListModel + ListView with launcher-style add/remove/move/displaced animations
    ListModel {
        id: tplModel
    }

    function syncTplModel() {
        const list = filteredTemplates || [];
        const nextIds = new Set(list.map(t => t.id));

        for (let i = tplModel.count - 1; i >= 0; i--) {
            if (!nextIds.has(tplModel.get(i).tplId)) {
                tplModel.remove(i);
            }
        }

        for (let target = 0; target < list.length; target++) {
            const t = list[target];
            let cur = -1;
            for (let j = target; j < tplModel.count; j++) {
                if (tplModel.get(j).tplId === t.id) {
                    cur = j;
                    break;
                }
            }
            if (cur === -1) {
                tplModel.insert(target, {
                    tplId: t.id,
                    name: t.name,
                    category: t.category,
                    docUrl: t.docUrl || ""
                });
            } else if (cur !== target) {
                tplModel.move(cur, target, 1);
            }
        }
    }

    onFilteredTemplatesChanged: syncTplModel()
    Component.onCompleted: syncTplModel()

    // Fixed-height scrollable M3E template list (steady viewport prevents pop-in while filtering)
    ClippingRectangle {
        visible: tplModel.count > 0
        Layout.fillWidth: true
        Layout.preferredHeight: 380
        radius: 18
        color: "transparent"

        ListView {
            id: tplFlick
            anchors.fill: parent
            model: tplModel
            spacing: 3
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            add: Transition {
                ParallelAnimation {
                    NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 150; easing.type: Easing.OutQuad }
                    SpringAnimation { property: "scale"; from: 0.92; to: 1.0; spring: Motion.popSpring; damping: Motion.popDamping }
                }
            }
            remove: Transition {
                ParallelAnimation {
                    NumberAnimation { property: "opacity"; to: 0.0; duration: 120; easing.type: Easing.InQuad }
                    NumberAnimation { property: "scale"; to: 0.92; duration: 120; easing.type: Easing.InQuad }
                }
            }
            move: Transition {
                NumberAnimation { properties: "y"; duration: 200; easing.type: Easing.OutCubic }
            }
            displaced: Transition {
                NumberAnimation { properties: "y"; duration: 200; easing.type: Easing.OutCubic }
            }

            delegate: Rectangle {
                id: tplRow
                required property string tplId
                required property string name
                required property string category
                required property string docUrl
                required property int index

                readonly property bool isFirst: index === 0
                readonly property bool isLast: index === tplModel.count - 1
                readonly property bool tplEnabled: ShellState.enabledTemplates.indexOf(tplId) !== -1

                width: tplFlick.width
                height: 48
                topLeftRadius: isFirst ? 18 : 6
                topRightRadius: isFirst ? 18 : 6
                bottomLeftRadius: isLast ? 18 : 6
                bottomRightRadius: isLast ? 18 : 6
                color: tplRowM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                MouseArea {
                    id: tplRowM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ShellState.toggleTemplate(tplRow.tplId)
                }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 12
                    spacing: 8

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        spacing: 0
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: tplRow.name
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: tplRow.category
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }

                    // Noctalia docs external link button
                    Rectangle {
                        visible: tplRow.docUrl.length > 0
                        Layout.preferredWidth: 26
                        Layout.preferredHeight: 26
                        radius: 13
                        color: docBtnM.containsMouse ? Theme.primaryContainer : "transparent"
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Text {
                            anchors.centerIn: parent
                            text: "󰏌"
                            color: docBtnM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 14
                        }

                        MouseArea {
                            id: docBtnM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Quickshell.execDetached(["xdg-open", tplRow.docUrl])
                        }
                    }

                    Rectangle {
                        Layout.preferredWidth: 44
                        Layout.preferredHeight: 24
                        Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
                        radius: 12
                        color: tplRow.tplEnabled ? Theme.primary : Theme.surfaceContainerHighest
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            x: tplRow.tplEnabled ? (parent.width - width - 3) : 3
                            width: 18
                            height: 18
                            radius: 9
                            color: tplRow.tplEnabled ? Theme.fgPrimary : Theme.fgSurfaceVariant
                            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                        }
                    }
                }
            }
        }
    }

    // Bottom action: Open custom templates folder (toggles apply/undo immediately)
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 38
        radius: 19
        color: openDirM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
        scale: openDirM.pressed ? 0.97 : 1.0
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
        Behavior on color { ColorAnimation { duration: Motion.fast } }

        Text {
            id: openDirTxt
            anchors.centerIn: parent
            text: "󰉋  Open custom templates folder"
            color: Theme.fgSurface
            font.family: Theme.fontSans
            font.pixelSize: 12
            font.weight: Font.Medium
        }

        MouseArea {
            id: openDirM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                ShellState.closeOverlay();
                Quickshell.execDetached(["xdg-open", ShellState.configDir + "/templates"]);
            }
        }
    }
}
