import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"

// Lazy-loaded Clipboard History popup backed by expd's built-in Rust
// wl-paste watcher (zero cliphist install or compositor autostart lines required).
LayerWindow {
    id: clipWin

    signal closedDone()

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: closing ? "none" : "exclusive"
    scope: "expressive-clipboard"

    property string query: ""
    property int selectedIdx: 0
    property bool closing: false

    readonly property var rawEntries: (Core.clipboard && Core.clipboard.length !== undefined) ? Core.clipboard : []
    readonly property var filteredEntries: {
        const q = query.trim().toLowerCase();
        if (!q) return rawEntries;
        const out = [];
        for (let i = 0; i < rawEntries.length; i++) {
            const e = rawEntries[i];
            if (e && String(e.preview || "").toLowerCase().indexOf(q) !== -1) {
                out.push(e);
            }
        }
        return out;
    }

    onQueryChanged: {
        selectedIdx = 0;
        clipList.positionViewAtBeginning();
    }

    property bool _closedEmitted: false

    function finishClose() {
        if (_closedEmitted) return;
        _closedEmitted = true;
        closeGuardTimer.stop();
        layerVisible = false;
        closedDone();
    }

    Timer {
        id: closeGuardTimer
        interval: 260
        onTriggered: clipWin.finishClose()
    }

    function closeAnimated() {
        if (closing) return;
        closing = true;
        Core.playSound("panelCollapse", 0);
        openAnim.stop();
        closeAnim.restart();
        closeGuardTimer.restart();
    }

    function pickCurrent() {
        if (filteredEntries.length === 0) return;
        const idx = Math.max(0, Math.min(filteredEntries.length - 1, selectedIdx));
        const entry = filteredEntries[idx];
        if (entry && entry.id) {
            Core.dispatch("clipboard.pick", { id: String(entry.id) });
        }
        closeAnimated();
    }

    function pickEntry(entry) {
        if (!entry || !entry.id) return;
        Core.playSound("tileClick", 0);
        Core.dispatch("clipboard.pick", { id: String(entry.id) });
        closeAnimated();
    }

    Component.onCompleted: {
        Core.dispatch("clipboard.list", {});
        Core.playSound("panelExpand", 0);
        card.opacity = 0.0;
        card.scale = 0.92;
        cardTranslate.y = -16;
        openAnim.restart();
        focusTimer.restart();
    }

    Timer {
        id: focusTimer
        interval: 30
        onTriggered: clipSearch.forceActiveFocus()
    }

    ParallelAnimation {
        id: openAnim
        NumberAnimation { target: card; property: "opacity"; from: 0.0; to: 1.0; duration: 90; easing.type: Easing.OutQuad }
        SpringAnimation { target: card; property: "scale"; from: 0.92; to: 1.0; spring: 7.5; damping: 0.42; epsilon: 0.004 }
        SpringAnimation { target: cardTranslate; property: "y"; from: -16; to: 0; spring: 7.5; damping: 0.42; epsilon: 0.4 }
    }

    SequentialAnimation {
        id: closeAnim
        ParallelAnimation {
            NumberAnimation { target: card; property: "opacity"; to: 0.0; duration: 110; easing.type: Easing.OutQuad }
            NumberAnimation { target: card; property: "scale"; to: 0.92; duration: 120; easing.type: Easing.InCubic }
            NumberAnimation { target: cardTranslate; property: "y"; to: -14; duration: 120; easing.type: Easing.InCubic }
        }
        ScriptAction {
            script: clipWin.finishClose()
        }
    }

    // Dismiss on click outside
    MouseArea {
        anchors.fill: parent
        onClicked: clipWin.closeAnimated()
    }

    Rectangle {
        id: card
        anchors.horizontalCenter: parent.horizontalCenter
        y: 46
        width: 448
        height: 468
        radius: 28
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder
        clip: true
        transformOrigin: Item.Top
        transform: Translate { id: cardTranslate; y: -16 }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 18
            spacing: 12

            // Header
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: "󰅌"
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }
                Text {
                    text: "Clipboard"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                }
                Text {
                    visible: clipWin.rawEntries.length > 0
                    text: "(" + clipWin.rawEntries.length + ")"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                }

                Item { Layout.fillWidth: true }

                Rectangle {
                    visible: clipWin.rawEntries.length > 0
                    Layout.preferredHeight: 28
                    Layout.preferredWidth: wipeTxt.implicitWidth + 18
                    radius: 14
                    color: Theme.surfaceContainerHigh
                    scale: wipeM.pressed ? 0.94 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    Rectangle {
                        anchors.fill: parent
                        radius: 14
                        color: Theme.alpha(Theme.error, 0.20)
                        opacity: wipeM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }

                    Text {
                        id: wipeTxt
                        anchors.centerIn: parent
                        text: "Clear all"
                        color: wipeM.containsMouse ? Theme.error : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }

                    MouseArea {
                        id: wipeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("tileClick", 0);
                            Core.dispatch("clipboard.clear", {});
                        }
                    }
                }
            }

            // Search pill
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 40
                radius: 20
                color: Theme.surfaceContainerHigh
                border.width: clipSearch.activeFocus ? 1.5 : 1
                border.color: clipSearch.activeFocus ? Theme.primary : Theme.glassBorder
                Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    spacing: 8

                    Text { text: "󰍉"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 15 }

                    TextInput {
                        id: clipSearch
                        Layout.fillWidth: true
                        color: Theme.fgSurface
                        selectionColor: Theme.primaryContainer
                        selectedTextColor: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        clip: true
                        onTextChanged: clipWin.query = text

                        Keys.onEscapePressed: clipWin.closeAnimated()
                        Keys.onReturnPressed: clipWin.pickCurrent()
                        Keys.onEnterPressed: clipWin.pickCurrent()
                        Keys.onDownPressed: {
                            if (clipWin.filteredEntries.length > 0) {
                                clipWin.selectedIdx = Math.min(clipWin.filteredEntries.length - 1, clipWin.selectedIdx + 1);
                                clipList.positionViewAtIndex(clipWin.selectedIdx, ListView.Contain);
                            }
                        }
                        Keys.onUpPressed: {
                            if (clipWin.filteredEntries.length > 0) {
                                clipWin.selectedIdx = Math.max(0, clipWin.selectedIdx - 1);
                                clipList.positionViewAtIndex(clipWin.selectedIdx, ListView.Contain);
                            }
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: clipSearch.text.length === 0
                            text: "Search clipboard history..."
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 13
                        }
                    }
                }
            }

            // Entries list
            ListView {
                id: clipList
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 6
                boundsBehavior: Flickable.StopAtBounds
                model: clipWin.filteredEntries

                delegate: Rectangle {
                    id: rowRect
                    required property var modelData
                    required property int index
                    readonly property bool isSel: clipWin.selectedIdx === index
                    readonly property bool isImg: Boolean(modelData && modelData.isImage)

                    width: clipList.width
                    height: isImg ? 80 : 48
                    radius: 16
                    color: isSel ? Theme.primaryContainer : Theme.surfaceContainer
                    scale: rowM.pressed ? 0.985 : 1.0
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    Rectangle {
                        anchors.fill: parent
                        radius: 16
                        color: Theme.alpha(Theme.fgSurface, 0.07)
                        opacity: (!rowRect.isSel && rowM.containsMouse) ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 8
                        spacing: 10

                        // Image thumbnail preview
                        Rectangle {
                            visible: rowRect.isImg
                            Layout.preferredWidth: 72
                            Layout.preferredHeight: 60
                            radius: 10
                            color: Theme.surfaceContainerHighest
                            clip: true

                            Image {
                                anchors.fill: parent
                                source: rowRect.isImg ? String(rowRect.modelData.imagePath || "") : ""
                                fillMode: Image.PreserveAspectCrop
                                asynchronous: true
                                smooth: true
                            }
                        }

                        // Text badge icon
                        Rectangle {
                            visible: !rowRect.isImg
                            Layout.preferredWidth: 28
                            Layout.preferredHeight: 28
                            radius: 14
                            color: rowRect.isSel ? Theme.alpha(Theme.fgPrimaryContainer, 0.14) : Theme.surfaceContainerHighest
                            Text {
                                anchors.centerIn: parent
                                text: "󰈙"
                                color: rowRect.isSel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 13
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: String((rowRect.modelData && rowRect.modelData.preview) || "")
                            color: rowRect.isSel ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: rowRect.isSel ? Font.Medium : Font.Normal
                            elide: Text.ElideRight
                            maximumLineCount: rowRect.isImg ? 1 : 2
                            wrapMode: Text.WrapAnywhere
                        }

                        // Per-item delete button
                        Rectangle {
                            Layout.preferredWidth: 26
                            Layout.preferredHeight: 26
                            radius: 13
                            color: "transparent"
                            opacity: (rowM.containsMouse || delM.containsMouse || rowRect.isSel) ? 0.9 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            z: 5

                            Rectangle {
                                anchors.fill: parent
                                radius: 13
                                color: Theme.alpha(Theme.error, 0.22)
                                opacity: delM.containsMouse ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            }

                            Text {
                                anchors.centerIn: parent
                                text: "×"
                                color: delM.containsMouse ? Theme.error : (rowRect.isSel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant)
                                font.family: Theme.fontSans
                                font.pixelSize: 15
                                font.weight: Font.Medium
                            }

                            MouseArea {
                                id: delM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: Core.dispatch("clipboard.delete", { id: String(rowRect.modelData.id) })
                            }
                        }
                    }

                    MouseArea {
                        id: rowM
                        anchors.fill: parent
                        anchors.rightMargin: 34
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: {
                            clipWin.selectedIdx = rowRect.index;
                            Core.playSound("hover", 0);
                        }
                        onClicked: clipWin.pickEntry(rowRect.modelData)
                    }
                }

                // Empty state
                Item {
                    visible: clipWin.filteredEntries.length === 0
                    anchors.centerIn: parent
                    width: parent.width
                    height: 120
                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 6
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: "󰅌"
                            color: Theme.alpha(Theme.fgSurfaceVariant, 0.45)
                            font.family: Theme.fontMono
                            font.pixelSize: 28
                        }
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: clipWin.query.trim().length > 0 ? "No matching clipboard entries" : "Clipboard history is empty"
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
