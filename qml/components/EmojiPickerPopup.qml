import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"

// Lazy-loaded Windows-style M3 Expressive Emoji Picker.
// Emoji catalog loading, keyword/alias search, and recent history live in Rust (`Core.emojiResults`).
LayerWindow {
    id: emojiWin

    signal closedDone()

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: "exclusive"
    scope: "expressive-emoji"

    property string query: ""
    property string activeCategory: "all"
    property int selectedIdx: 0
    property string sessionBuffer: ""
    property bool closing: false
    property string hoveredKw: ""
    property string hoveredCh: ""

    readonly property var categories: [
        { id: "all",        icon: "All", tip: "All" },
        { id: "smileys",    icon: "😀",  tip: "Smileys" },
        { id: "people",     icon: "👋",  tip: "People" },
        { id: "nature",     icon: "🐶",  tip: "Nature" },
        { id: "food",       icon: "🍕",  tip: "Food" },
        { id: "travel",     icon: "✈️",  tip: "Travel" },
        { id: "activities", icon: "⚽",  tip: "Activities" },
        { id: "objects",    icon: "💡",  tip: "Objects" },
        { id: "symbols",    icon: "❤️",  tip: "Symbols" },
        { id: "flags",      icon: "🚩",  tip: "Flags" }
    ]

    readonly property var resultsObj: Core.emojiResults || ({ items: [], recent: [], total: 0 })
    readonly property var items: (resultsObj.items && resultsObj.items.length !== undefined) ? resultsObj.items : []
    readonly property var recentItems: (resultsObj.recent && resultsObj.recent.length !== undefined) ? resultsObj.recent : []
    readonly property bool showRecentSection: activeCategory === "all" && query.trim().length === 0 && recentItems.length > 0
    readonly property int totalCount: Number(resultsObj.total || items.length)
    readonly property int cols: 8

    function runSearch() {
        Core.dispatch("emoji.search", { query: query, category: activeCategory });
    }

    onQueryChanged: {
        selectedIdx = 0;
        runSearch();
        emojiGrid.positionViewAtBeginning();
    }

    onActiveCategoryChanged: {
        selectedIdx = 0;
        runSearch();
        emojiGrid.positionViewAtBeginning();
    }

    onItemsChanged: {
        if (selectedIdx >= items.length) selectedIdx = 0;
    }

    function closeAnimated() {
        if (closing) return;
        closing = true;
        openAnim.stop();
        closeAnim.restart();
    }

    function pickEmoji(ch) {
        if (!ch) return;
        Core.dispatch("emoji.pick", { ch: ch, query: query, category: activeCategory });
        sessionBuffer += ch;
        Core.copyToClipboard(sessionBuffer);
        copiedBadgeTimer.restart();
        copiedBadge.visible = true;
    }

    function pickCurrent() {
        if (items.length === 0) return;
        const idx = Math.max(0, Math.min(items.length - 1, selectedIdx));
        const it = items[idx];
        if (it && it.ch) pickEmoji(String(it.ch));
    }

    Component.onCompleted: {
        runSearch();
        card.opacity = 0.0;
        card.scale = 0.90;
        cardTrans.y = 14;
        openAnim.restart();
        focusTimer.restart();
    }

    Timer {
        id: focusTimer
        interval: 30
        onTriggered: searchInput.forceActiveFocus()
    }

    Timer {
        id: copiedBadgeTimer
        interval: 1200
        onTriggered: copiedBadge.visible = false
    }

    ParallelAnimation {
        id: openAnim
        NumberAnimation { target: card; property: "opacity"; from: 0.0; to: 1.0; duration: 120; easing.type: Easing.OutQuad }
        SpringAnimation { target: card; property: "scale"; from: 0.90; to: 1.0; spring: 8.5; damping: 0.42; epsilon: 0.004 }
        SpringAnimation { target: cardTrans; property: "y"; from: 14; to: 0; spring: 8.5; damping: 0.42; epsilon: 0.4 }
    }

    SequentialAnimation {
        id: closeAnim
        ParallelAnimation {
            NumberAnimation { target: card; property: "opacity"; to: 0.0; duration: 110; easing.type: Easing.OutQuad }
            NumberAnimation { target: card; property: "scale"; to: 0.90; duration: 130; easing.type: Easing.InCubic }
            NumberAnimation { target: cardTrans; property: "y"; to: 12; duration: 130; easing.type: Easing.InCubic }
        }
        ScriptAction {
            script: emojiWin.closedDone()
        }
    }

    // Dismiss on backdrop click
    MouseArea {
        anchors.fill: parent
        onClicked: emojiWin.closeAnimated()
    }

    Rectangle {
        id: card
        property real dragOffX: 0
        property real dragOffY: 0
        x: Math.max(12, Math.min(parent.width - width - 12, Math.round((parent.width - width) / 2) + dragOffX))
        y: Math.max(12, Math.min(parent.height - height - 12, Math.round((parent.height - height) / 2) + dragOffY))
        width: 420
        height: 444
        radius: 26
        color: Theme.glassSurfaceHigh
        border.width: 1
        border.color: Theme.glassBorder
        clip: true
        transform: Translate { id: cardTrans; y: 14 }

        // Absorb clicks on card surface
        MouseArea { anchors.fill: parent }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 16
            spacing: 10

            // Header (drag handle)
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: "󰞅"
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }
                Text {
                    text: "Emoji"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                }
                Text {
                    visible: emojiWin.totalCount > 0
                    text: "(" + emojiWin.totalCount + ")"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                }

                Item { Layout.fillWidth: true }

                Rectangle {
                    id: copiedBadge
                    visible: false
                    Layout.preferredHeight: 22
                    Layout.preferredWidth: cbTxt.implicitWidth + 14
                    radius: 11
                    color: Theme.primaryContainer
                    Text {
                        id: cbTxt
                        anchors.centerIn: parent
                        text: "Copied " + emojiWin.sessionBuffer
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.DemiBold
                        elide: Text.ElideLeft
                        width: Math.min(implicitWidth, 120)
                    }
                }

                Rectangle {
                    Layout.preferredWidth: 28
                    Layout.preferredHeight: 28
                    radius: 14
                    color: "transparent"
                    Rectangle {
                        anchors.fill: parent
                        radius: 14
                        color: Theme.alpha(Theme.fgSurface, 0.10)
                        opacity: closeM.containsMouse ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                    }
                    Text {
                        anchors.centerIn: parent
                        text: "×"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 16
                    }
                    MouseArea {
                        id: closeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: emojiWin.closeAnimated()
                    }
                }
            }

            // Search pill
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 40
                radius: 20
                color: Theme.surfaceContainerHigh
                border.width: searchInput.activeFocus ? 1.5 : 1
                border.color: searchInput.activeFocus ? Theme.primary : Theme.glassBorder
                Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    spacing: 8

                    Text { text: "󰍉"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 15 }

                    TextInput {
                        id: searchInput
                        Layout.fillWidth: true
                        color: Theme.fgSurface
                        selectionColor: Theme.primaryContainer
                        selectedTextColor: Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        clip: true
                        onTextChanged: emojiWin.query = text

                        Keys.onEscapePressed: emojiWin.closeAnimated()
                        Keys.onReturnPressed: emojiWin.pickCurrent()
                        Keys.onEnterPressed: emojiWin.pickCurrent()
                        Keys.onRightPressed: {
                            if (emojiWin.items.length > 0 && cursorPosition === text.length) {
                                emojiWin.selectedIdx = Math.min(emojiWin.items.length - 1, emojiWin.selectedIdx + 1);
                                emojiGrid.positionViewAtIndex(emojiWin.selectedIdx, GridView.Contain);
                            }
                        }
                        Keys.onLeftPressed: {
                            if (emojiWin.items.length > 0 && cursorPosition === 0) {
                                emojiWin.selectedIdx = Math.max(0, emojiWin.selectedIdx - 1);
                                emojiGrid.positionViewAtIndex(emojiWin.selectedIdx, GridView.Contain);
                            }
                        }
                        Keys.onDownPressed: {
                            if (emojiWin.items.length > 0) {
                                emojiWin.selectedIdx = Math.min(emojiWin.items.length - 1, emojiWin.selectedIdx + emojiWin.cols);
                                emojiGrid.positionViewAtIndex(emojiWin.selectedIdx, GridView.Contain);
                            }
                        }
                        Keys.onUpPressed: {
                            if (emojiWin.items.length > 0) {
                                emojiWin.selectedIdx = Math.max(0, emojiWin.selectedIdx - emojiWin.cols);
                                emojiGrid.positionViewAtIndex(emojiWin.selectedIdx, GridView.Contain);
                            }
                        }

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: searchInput.text.length === 0
                            text: "Search emojis (e.g. fire, laugh, heart)..."
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 13
                        }
                    }
                }
            }

            // Category strip
            RowLayout {
                Layout.fillWidth: true
                spacing: 2

                Repeater {
                    model: emojiWin.categories
                    delegate: Rectangle {
                        id: catBtn
                        required property var modelData
                        readonly property bool active: emojiWin.activeCategory === modelData.id
                        Layout.fillWidth: true
                        Layout.preferredHeight: 30
                        radius: 15
                        color: active ? Theme.primaryContainer : Theme.alpha(Theme.primaryContainer, 0.0)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        Rectangle {
                            anchors.fill: parent
                            radius: 15
                            color: Theme.alpha(Theme.fgSurface, 0.08)
                            opacity: (!catBtn.active && catM.containsMouse) ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                        }

                        Text {
                            anchors.centerIn: parent
                            text: catBtn.modelData.icon
                            color: catBtn.active ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: catBtn.modelData.id === "all" ? 10 : 14
                            font.weight: catBtn.active ? Font.Bold : Font.Medium
                        }

                        MouseArea {
                            id: catM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: emojiWin.activeCategory = catBtn.modelData.id
                        }
                    }
                }
            }

            // Recent sub-section (at top of "All" when not searching, ordered by times used)
            ColumnLayout {
                visible: emojiWin.showRecentSection
                Layout.fillWidth: true
                spacing: 4

                Text {
                    text: "RECENT"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 9
                    font.weight: Font.Bold
                    font.letterSpacing: 0.6
                }

                Grid {
                    Layout.fillWidth: true
                    columns: emojiWin.cols
                    rowSpacing: 2
                    columnSpacing: 0

                    Repeater {
                        model: emojiWin.recentItems
                        delegate: Item {
                            id: recCell
                            required property var modelData
                            width: Math.floor((card.width - 32) / emojiWin.cols)
                            height: 38

                            Rectangle {
                                anchors.fill: parent
                                anchors.margins: 2
                                radius: 10
                                color: Theme.alpha(Theme.fgSurface, 0.08)
                                opacity: recM.containsMouse ? 1.0 : 0.0
                                Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                            }

                            Text {
                                anchors.centerIn: parent
                                text: String((recCell.modelData && recCell.modelData.ch) || "")
                                font.pixelSize: 20
                                scale: recM.pressed ? 0.86 : (recM.containsMouse ? 1.12 : 1.0)
                                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                            }

                            MouseArea {
                                id: recM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: {
                                    emojiWin.hoveredCh = String((recCell.modelData && recCell.modelData.ch) || "");
                                    const cnt = Number((recCell.modelData && recCell.modelData.count) || 0);
                                    const kw = String((recCell.modelData && recCell.modelData.kw) || "");
                                    emojiWin.hoveredKw = (cnt > 0 ? ("Used " + cnt + "× · ") : "") + kw;
                                }
                                onClicked: emojiWin.pickEmoji(String((recCell.modelData && recCell.modelData.ch) || ""))
                            }
                        }
                    }
                }
            }

            // Section header
            Text {
                visible: emojiWin.showRecentSection || (emojiWin.activeCategory !== "all" && emojiWin.query.trim().length === 0)
                text: emojiWin.activeCategory === "all" ? "ALL" : emojiWin.activeCategory.toUpperCase()
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 9
                font.weight: Font.Bold
                font.letterSpacing: 0.6
            }

            // 8-column emoji grid
            GridView {
                id: emojiGrid
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                cellWidth: Math.floor(width / emojiWin.cols)
                cellHeight: 46
                boundsBehavior: Flickable.StopAtBounds
                model: emojiWin.items

                delegate: Item {
                    id: cell
                    required property var modelData
                    required property int index
                    readonly property bool isSel: emojiWin.selectedIdx === index
                    width: emojiGrid.cellWidth
                    height: emojiGrid.cellHeight

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 2
                        radius: 12
                        color: cell.isSel ? Theme.primaryContainer : "transparent"
                        scale: cellM.pressed ? 0.86 : (cellM.containsMouse ? 1.12 : 1.0)
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        Rectangle {
                            anchors.fill: parent
                            radius: 12
                            color: Theme.alpha(Theme.fgSurface, 0.08)
                            opacity: (!cell.isSel && cellM.containsMouse) ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                        }

                        Text {
                            anchors.centerIn: parent
                            text: String((cell.modelData && cell.modelData.ch) || "")
                            font.pixelSize: 22
                        }
                    }

                    MouseArea {
                        id: cellM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: {
                            emojiWin.selectedIdx = cell.index;
                            emojiWin.hoveredCh = String((cell.modelData && cell.modelData.ch) || "");
                            emojiWin.hoveredKw = String((cell.modelData && cell.modelData.kw) || "");
                        }
                        onClicked: emojiWin.pickEmoji(String((cell.modelData && cell.modelData.ch) || ""))
                    }
                }

                Item {
                    visible: emojiWin.items.length === 0
                    anchors.centerIn: parent
                    width: parent.width
                    height: 100
                    Text {
                        anchors.centerIn: parent
                        text: "No matching emojis"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                    }
                }
            }

            // Preview footer
            RowLayout {
                Layout.fillWidth: true
                Layout.preferredHeight: 24
                spacing: 8

                Text {
                    text: emojiWin.hoveredCh || (emojiWin.items[emojiWin.selectedIdx] ? String(emojiWin.items[emojiWin.selectedIdx].ch) : "")
                    font.pixelSize: 15
                }
                Text {
                    Layout.fillWidth: true
                    text: {
                        const kw = emojiWin.hoveredKw || (emojiWin.items[emojiWin.selectedIdx] ? String(emojiWin.items[emojiWin.selectedIdx].kw) : "");
                        return kw.length > 0 ? kw : "Click or press Enter to copy";
                    }
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }
                Text {
                    text: "Esc to close"
                    color: Theme.alpha(Theme.fgSurfaceVariant, 0.7)
                    font.family: Theme.fontMono
                    font.pixelSize: 9
                }
            }
        }
    }
}
