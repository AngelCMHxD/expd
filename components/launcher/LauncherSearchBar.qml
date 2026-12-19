import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Rectangle {
    id: searchBarRoot
    required property var launcher
    required property var appsModel
    required property var resultsModel
    property alias input: searchInput
    Layout.fillWidth: true
    Layout.preferredHeight: 46
    radius: Theme.radiusPill
    color: Theme.surfaceContainerHigh
    border.width: searchInput.activeFocus ? 1.5 : 1
    border.color: searchInput.activeFocus ? Theme.primary : Theme.glassBorder
    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 10
        spacing: 10

        Text {
            id: searchModeIcon
            text: searchBarRoot.launcher.queryMode === "bang" ? "󱐋"
                : (searchBarRoot.launcher.queryMode === "calc" ? "󰪚"
                : (searchBarRoot.launcher.queryMode === "run" ? "󰆍"
                : (searchBarRoot.launcher.queryMode === "web" ? "󰖟" : "󰍉")))
            color: Theme.primary
            font.family: Theme.fontMono
            font.pixelSize: 17
            onTextChanged: modeIconPop.restart()
            SequentialAnimation {
                id: modeIconPop
                NumberAnimation { target: searchModeIcon; property: "scale"; to: 0.72; duration: 60; easing.type: Easing.InQuad }
                SpringAnimation { target: searchModeIcon; property: "scale"; to: 1.0; spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 }
            }
        }

        TextInput {
            id: searchInput
            Layout.fillWidth: true
            color: Theme.fgSurface
            selectionColor: Theme.primaryContainer
            selectedTextColor: Theme.fgPrimaryContainer
            font.family: Theme.fontSans
            font.pixelSize: 14
            clip: true

            onTextChanged: searchBarRoot.launcher.query = text

            Keys.onEscapePressed: {
                if (searchInput.text.length > 0) searchInput.text = "";
                else ShellState.closeOverlay();
            }
            Keys.onReturnPressed: searchBarRoot.launcher.launchSelected()
            Keys.onEnterPressed: searchBarRoot.launcher.launchSelected()
            Keys.onTabPressed: event => {
                if (!searchBarRoot.launcher.isSearchMode) {
                    searchBarRoot.launcher.listViewMode = !searchBarRoot.launcher.listViewMode;
                }
                event.accepted = true;
            }
            Keys.onRightPressed: {
                if (!searchBarRoot.launcher.isSearchMode && !searchBarRoot.launcher.listViewMode) {
                    if (searchBarRoot.launcher.selectedIdx + 1 < searchBarRoot.appsModel.count) {
                        searchBarRoot.launcher.selectedIdx++;
                        searchBarRoot.launcher.ensureSelectedVisible();
                    }
                }
            }
            Keys.onLeftPressed: {
                if (!searchBarRoot.launcher.isSearchMode && !searchBarRoot.launcher.listViewMode) {
                    if (searchBarRoot.launcher.selectedIdx > 0) {
                        searchBarRoot.launcher.selectedIdx--;
                        searchBarRoot.launcher.ensureSelectedVisible();
                    }
                }
            }
            Keys.onDownPressed: {
                const maxCount = searchBarRoot.launcher.isSearchMode ? searchBarRoot.resultsModel.count : searchBarRoot.appsModel.count;
                const step = (searchBarRoot.launcher.isSearchMode || searchBarRoot.launcher.listViewMode) ? 1 : 6;
                if (maxCount > 0) {
                    searchBarRoot.launcher.selectedIdx = Math.min(maxCount - 1, searchBarRoot.launcher.selectedIdx + step);
                    searchBarRoot.launcher.ensureSelectedVisible();
                }
            }
            Keys.onUpPressed: {
                const step = (searchBarRoot.launcher.isSearchMode || searchBarRoot.launcher.listViewMode) ? 1 : 6;
                searchBarRoot.launcher.selectedIdx = Math.max(0, searchBarRoot.launcher.selectedIdx - step);
                searchBarRoot.launcher.ensureSelectedVisible();
            }

            Text {
                anchors.verticalCenter: parent.verticalCenter
                visible: searchInput.text.length === 0
                text: "Search apps, !bang, = math, > run, ? web..."
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 14
            }
        }

        // Active prefix mode badge (animated pop-in/out)
        Rectangle {
            readonly property bool shown: searchBarRoot.launcher.isSearchMode && searchBarRoot.launcher.queryMode !== "search"
            visible: opacity > 0.01 || Layout.preferredWidth > 1
            opacity: shown ? 1.0 : 0.0
            scale: shown ? 1.0 : 0.72
            Layout.preferredHeight: 22
            Layout.preferredWidth: shown ? (modeBadgeTxt.implicitWidth + 14) : 0
            radius: 11
            color: Theme.primaryContainer
            clip: true

            Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }

            Text {
                id: modeBadgeTxt
                anchors.centerIn: parent
                text: searchBarRoot.launcher.queryMode.toUpperCase()
                color: Theme.fgPrimaryContainer
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Bold
            }
        }

        // Clear button (animated pop-in/out)
        Rectangle {
            readonly property bool shown: searchInput.text.length > 0
            visible: opacity > 0.01 || Layout.preferredWidth > 1
            opacity: shown ? 1.0 : 0.0
            scale: shown ? (clrM.pressed ? 0.88 : 1.0) : 0.6
            Layout.preferredWidth: shown ? 26 : 0
            Layout.preferredHeight: 26
            radius: 13
            color: clrM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
            Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text { anchors.centerIn: parent; text: "󰅖"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 13 }
            MouseArea {
                id: clrM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: searchInput.text = ""
            }
        }

        // Grid / List view toggle (Browse mode, animated)
        Rectangle {
            readonly property bool shown: !searchBarRoot.launcher.isSearchMode
            visible: opacity > 0.01 || Layout.preferredWidth > 1
            opacity: shown ? 1.0 : 0.0
            scale: shown ? (viewToggleM.pressed ? 0.88 : 1.0) : 0.6
            Layout.preferredWidth: shown ? 30 : 0
            Layout.preferredHeight: 30
            radius: 15
            color: viewToggleM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
            Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Text {
                anchors.centerIn: parent
                text: searchBarRoot.launcher.listViewMode ? "󰕰" : "󰉹"
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 15
            }
            MouseArea {
                id: viewToggleM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: searchBarRoot.launcher.listViewMode = !searchBarRoot.launcher.listViewMode
            }
        }
    }
}
