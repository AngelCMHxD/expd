import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import "../../theme"

// Searchable dropdown font picker using Qt.fontFamilies() (loaded lazily on open).
Item {
    id: root

    property string currentFont: ""
    property bool previewMono: false
    signal fontSelected(string family)

    Layout.fillWidth: true
    Layout.preferredHeight: 34
    implicitHeight: 34
    implicitWidth: 220

    property var _allFonts: []
    property var _filteredFonts: []
    property string _searchQuery: ""

    function _loadFonts() {
        const raw = Qt.fontFamilies();
        const arr = [];
        if (raw && raw.length !== undefined) {
            for (let i = 0; i < raw.length; i++) {
                const name = String(raw[i] || "").trim();
                if (name.length > 0) arr.push(name);
            }
        }
        arr.sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase()));
        _allFonts = arr;
        _updateFilter();
    }

    function _updateFilter() {
        const q = String(_searchQuery || "").trim().toLowerCase();
        if (q.length === 0) {
            _filteredFonts = _allFonts;
            return;
        }
        const out = [];
        for (let i = 0; i < _allFonts.length; i++) {
            if (_allFonts[i].toLowerCase().indexOf(q) !== -1) {
                out.push(_allFonts[i]);
            }
        }
        _filteredFonts = out;
    }

    function _selectFont(name) {
        const chosen = String(name || "").trim();
        if (chosen.length === 0) return;
        root.fontSelected(chosen);
        popup.close();
    }

    // Trigger button
    Rectangle {
        id: trigger
        anchors.fill: parent
        radius: 10
        color: Theme.surfaceContainerHigh
        border.width: popup.opened ? 1.5 : 1
        border.color: popup.opened ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.4)

        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

        // Opacity-based hover overlay (avoids muddy ColorAnimation from transparent)
        Rectangle {
            anchors.fill: parent
            radius: parent.radius
            color: Theme.alpha(Theme.fgSurface, 0.06)
            opacity: triggerM.containsMouse && !popup.opened ? 1.0 : 0.0
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 10
            spacing: 8

            Text {
                Layout.fillWidth: true
                text: root.currentFont.length > 0 ? root.currentFont : "Select font…"
                color: Theme.fgSurface
                font.family: root.currentFont.length > 0 ? root.currentFont : (root.previewMono ? Theme.fontMono : Theme.fontSans)
                font.pixelSize: root.previewMono ? 11 : 12
                elide: Text.ElideRight
            }

            Text {
                text: popup.opened ? "󰅃" : "󰅀"
                color: popup.opened ? Theme.primary : Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 13
            }
        }

        MouseArea {
            id: triggerM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: {
                if (popup.opened) popup.close();
                else popup.open();
            }
        }
    }

    // Floating searchable dropdown
    Popup {
        id: popup
        y: trigger.height + 6
        x: 0
        width: trigger.width
        height: Math.min(310, Math.max(120, root._filteredFonts.length * 36 + 60))
        padding: 0
        modal: false
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent

        onAboutToShow: {
            if (root._allFonts.length === 0) root._loadFonts();
            root._searchQuery = "";
            searchInput.text = "";
            root._updateFilter();
        }

        onOpened: {
            searchInput.forceActiveFocus();
            // Scroll current font into view
            const idx = root._filteredFonts.indexOf(root.currentFont);
            if (idx >= 0) {
                fontList.positionViewAtIndex(idx, ListView.Center);
            } else {
                fontList.positionViewAtBeginning();
            }
        }

        enter: Transition {
            ParallelAnimation {
                NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 140; easing.type: Easing.OutCubic }
                NumberAnimation { property: "scale"; from: 0.96; to: 1.0; duration: 170; easing.type: Easing.OutCubic }
            }
        }
        exit: Transition {
            NumberAnimation { property: "opacity"; from: 1.0; to: 0.0; duration: 100; easing.type: Easing.InQuad }
        }

        background: Rectangle {
            radius: 14
            color: Theme.surfaceContainer
            border.width: 1
            border.color: Theme.alpha(Theme.outlineVariant, 0.5)
        }

        contentItem: ColumnLayout {
            spacing: 0

            // Search bar
            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 46

                Rectangle {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    anchors.topMargin: 8
                    anchors.bottomMargin: 4
                    radius: 10
                    color: Theme.surfaceContainerHigh
                    border.width: searchInput.activeFocus ? 1.2 : 1
                    border.color: searchInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 6

                        Text {
                            text: "󰍉"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 13
                        }

                        Item {
                            Layout.fillWidth: true
                            Layout.fillHeight: true

                            Text {
                                anchors.fill: parent
                                verticalAlignment: Text.AlignVCenter
                                text: "Search fonts…"
                                color: Theme.alpha(Theme.fgSurfaceVariant, 0.7)
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                visible: searchInput.text.length === 0
                            }

                            TextInput {
                                id: searchInput
                                anchors.fill: parent
                                verticalAlignment: TextInput.AlignVCenter
                                color: Theme.fgSurface
                                selectionColor: Theme.primaryContainer
                                selectedTextColor: Theme.fgPrimaryContainer
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                clip: true
                                onTextChanged: {
                                    root._searchQuery = text;
                                    root._updateFilter();
                                    fontList.positionViewAtBeginning();
                                }
                                onAccepted: {
                                    if (root._filteredFonts.length > 0) {
                                        root._selectFont(root._filteredFonts[0]);
                                    }
                                }
                            }
                        }

                        Rectangle {
                            visible: searchInput.text.length > 0
                            Layout.preferredWidth: 20
                            Layout.preferredHeight: 20
                            radius: 10
                            color: clearM.containsMouse ? Theme.alpha(Theme.fgSurface, 0.14) : "transparent"

                            Text {
                                anchors.centerIn: parent
                                text: "×"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 13
                            }

                            MouseArea {
                                id: clearM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    searchInput.text = "";
                                    searchInput.forceActiveFocus();
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                Layout.leftMargin: 10
                Layout.rightMargin: 10
                Layout.bottomMargin: 4
                color: Theme.alpha(Theme.outlineVariant, 0.28)
            }

            // Font list
            ListView {
                id: fontList
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.leftMargin: 6
                Layout.rightMargin: 6
                Layout.bottomMargin: 6
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                spacing: 2
                model: root._filteredFonts

                ScrollBar.vertical: ScrollBar {
                    policy: ScrollBar.AsNeeded
                    width: 4
                    contentItem: Rectangle {
                        radius: 2
                        color: Theme.alpha(Theme.fgSurfaceVariant, 0.35)
                    }
                }

                delegate: Rectangle {
                    id: row
                    required property string modelData
                    readonly property bool isSelected: modelData === root.currentFont

                    width: ListView.view.width - 6
                    height: 34
                    radius: 8
                    color: isSelected ? Theme.primaryContainer : "transparent"

                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        visible: !row.isSelected
                        color: Theme.alpha(Theme.fgSurface, 0.08)
                        opacity: rowM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 8

                        Text {
                            Layout.fillWidth: true
                            text: row.modelData
                            color: row.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: row.modelData
                            font.pixelSize: 12
                            font.weight: row.isSelected ? Font.DemiBold : Font.Normal
                            elide: Text.ElideRight
                        }

                        Text {
                            visible: row.isSelected
                            text: "󰄬"
                            color: Theme.primary
                            font.family: Theme.fontMono
                            font.pixelSize: 14
                        }
                    }

                    MouseArea {
                        id: rowM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root._selectFont(row.modelData)
                    }
                }

                Text {
                    anchors.centerIn: parent
                    visible: root._filteredFonts.length === 0
                    text: "No matching fonts"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }
            }
        }
    }
}
