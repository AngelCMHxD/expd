import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import "../theme"
import "../services"

// M3 Expressive Clipboard History Popup (backed by cliphist + wl-copy)
PanelWindow {
    id: clipWin

    required property var modelData
    screen: modelData

    readonly property bool isOpen: ShellState.activeOverlay === "clipboard" && Umbriel.isOverlayOutput(modelData)
    property bool windowVisible: false
    visible: windowVisible

    Timer {
        id: openTrigger
        interval: 25
        onTriggered: {
            card.state = "open";
            clipSearch.forceActiveFocus();
        }
    }

    // Safety timer so the Wayland layer surface ALWAYS unmaps after closing
    Timer {
        id: closeHideTimer
        interval: 160
        onTriggered: {
            if (!clipWin.isOpen) clipWin.windowVisible = false;
        }
    }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    margins {
        top: 34
        bottom: ShellState.dockMode === "off" ? 0 : (ShellState.dockMode === "popup" ? 74 : 54)
    }

    exclusiveZone: 0
    color: "transparent"

    WlrLayershell.namespace: "expressive-shade"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: isOpen ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    property bool hasCliphist: true
    property var rawEntries: []
    property string query: ""
    property int selectedIdx: 0
    property real lastMouseX: -1
    property real lastMouseY: -1

    onQueryChanged: selectedIdx = 0

    readonly property var filteredEntries: {
        const q = query.trim().toLowerCase();
        if (!q) return rawEntries;
        return rawEntries.filter(e => e.preview.toLowerCase().includes(q));
    }

    property var _buf: []

    readonly property string thumbDir: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/expressive-cliphist"

    Process {
        id: listProc
        command: [
            "python3", "-c",
            "import json, os, re, shutil, subprocess, sys\n" +
            "if not shutil.which('cliphist'):\n" +
            "    print('__MISSING__'); sys.exit(0)\n" +
            "tdir = sys.argv[1]\n" +
            "os.makedirs(tdir, exist_ok=True)\n" +
            "out = subprocess.check_output(['cliphist', 'list'], text=True, errors='replace').splitlines()[:60]\n" +
            "pat = re.compile(r'^\\[\\[\\s*binary data\\s+.*?\\b(png|jpe?g|webp|gif|bmp)\\b(.*?)\\]\\]$', re.I)\n" +
            "for line in out:\n" +
            "    if '\\t' not in line: continue\n" +
            "    eid, prev = line.split('\\t', 1)\n" +
            "    prev = prev.strip()\n" +
            "    m = pat.match(prev)\n" +
            "    is_img = bool(m)\n" +
            "    img_path = ''\n" +
            "    mime = ''\n" +
            "    if m:\n" +
            "        ext = m.group(1).lower()\n" +
            "        mime = 'image/' + ('jpeg' if ext == 'jpg' else ext)\n" +
            "        fp = os.path.join(tdir, f'{eid}.{ext}')\n" +
            "        if not os.path.exists(fp):\n" +
            "            try:\n" +
            "                data = subprocess.check_output(['cliphist', 'decode', eid])\n" +
            "                with open(fp, 'wb') as f: f.write(data)\n" +
            "            except Exception:\n" +
            "                fp = ''\n" +
            "        if fp and os.path.exists(fp): img_path = 'file://' + fp\n" +
            "    print(json.dumps({'id': eid, 'preview': prev, 'isImage': is_img, 'imagePath': img_path, 'mime': mime}))",
            clipWin.thumbDir
        ]
        stdout: SplitParser {
            onRead: line => {
                if (line === "__MISSING__") {
                    clipWin.hasCliphist = false;
                    return;
                }
                if (!line || !line.trim()) return;
                try {
                    clipWin._buf.push(JSON.parse(line));
                } catch (e) {}
            }
        }
        onExited: {
            clipWin.rawEntries = clipWin._buf;
            clipWin._buf = [];
        }
    }

    Connections {
        target: ShellState
        function onDependencyInstalled(pkgs) {
            if (clipWin.isOpen) {
                clipWin.hasCliphist = true;
                clipWin._buf = [];
                if (!listProc.running) listProc.running = true;
            }
        }
    }

    onIsOpenChanged: {
        if (isOpen) {
            closeHideTimer.stop();
            query = "";
            selectedIdx = 0;
            lastMouseX = -1;
            lastMouseY = -1;
            clipSearch.text = "";
            hasCliphist = true;
            _buf = [];
            listProc.running = true;
            card.state = "closed";
            windowVisible = true;
            clipList.positionViewAtBeginning();
            openTrigger.restart();
        } else {
            openTrigger.stop();
            card.state = "closed";
            closeHideTimer.restart();
        }
    }

    function pickEntry(entry) {
        if (!entry || !hasCliphist) return;
        if (!ShellState.hasWlCopy) {
            ShellState.missingDependencyNotice("Clipboard", "edit-paste", "Clipboard copy unavailable", "Install wl-clipboard to copy items from clipboard history.");
            return;
        }
        if (entry.isImage && entry.mime) {
            Quickshell.execDetached(["sh", "-c", "cliphist decode \"$1\" | wl-copy --type \"$2\"", "_", entry.id, entry.mime]);
        } else {
            Quickshell.execDetached(["sh", "-c", "cliphist decode \"$1\" | wl-copy", "_", entry.id]);
        }
        ShellState.closeOverlay();
    }

    function wipeHistory() {
        if (!hasCliphist) return;
        Quickshell.execDetached(["cliphist", "wipe"]);
        rawEntries = [];
    }

    MouseArea {
        anchors.fill: parent
        onClicked: ShellState.closeOverlay()
    }

    Rectangle {
        id: card
        anchors.horizontalCenter: parent.horizontalCenter
        y: 12
        width: 440
        height: 460
        radius: Theme.radiusExtraLarge
        color: Theme.glassSurface
        border.width: 1
        border.color: Theme.glassBorder

        MouseArea { anchors.fill: parent }

        transformOrigin: Item.Top
        state: "closed"
        opacity: 0.0
        scale: 0.92
        transform: Translate { id: cardTranslate; y: -16 }

        states: [
            State {
                name: "open"
                PropertyChanges { target: card; opacity: 1.0; scale: 1.0 }
                PropertyChanges { target: cardTranslate; y: 0 }
            },
            State {
                name: "closed"
                PropertyChanges { target: card; opacity: 0.0; scale: 0.92 }
                PropertyChanges { target: cardTranslate; y: -16 }
            }
        ]

        transitions: [
            Transition {
                from: "closed"; to: "open"
                ParallelAnimation {
                    NumberAnimation { target: card; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                    SpringAnimation { target: card; property: "scale"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                    SpringAnimation { target: cardTranslate; property: "y"; spring: 7.5; damping: 0.36; epsilon: 0.004 }
                }
            },
            Transition {
                from: "open"; to: "closed"
                SequentialAnimation {
                    ParallelAnimation {
                        NumberAnimation { target: card; property: "opacity"; duration: 120; easing.type: Easing.OutQuad }
                        NumberAnimation { target: card; property: "scale"; duration: 130; easing.type: Easing.InCubic }
                        NumberAnimation { target: cardTranslate; property: "y"; duration: 130; easing.type: Easing.InCubic }
                    }
                    ScriptAction {
                        script: { if (!clipWin.isOpen) clipWin.windowVisible = false; }
                    }
                }
            }
        ]

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 18
            spacing: 12

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: "󰅌  Clipboard"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                }

                Item { Layout.fillWidth: true }

                Rectangle {
                    visible: clipWin.hasCliphist && clipWin.rawEntries.length > 0
                    Layout.preferredHeight: 26
                    Layout.preferredWidth: wipeTxt.implicitWidth + 16
                    radius: Theme.radiusPill
                    color: wipeM.containsMouse ? Theme.error : Theme.surfaceContainerHigh

                    Text {
                        id: wipeTxt
                        anchors.centerIn: parent
                        text: "Clear all"
                        color: wipeM.containsMouse ? Theme.fgError : Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }

                    MouseArea {
                        id: wipeM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: clipWin.wipeHistory()
                    }
                }
            }

            // Search pill
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 40
                radius: Theme.radiusPill
                color: Theme.surfaceContainerHigh
                border.width: clipSearch.activeFocus ? 1.5 : 1
                border.color: clipSearch.activeFocus ? Theme.primary : Theme.glassBorder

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
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        clip: true
                        onTextChanged: clipWin.query = text
                        Keys.onEscapePressed: ShellState.closeOverlay()
                        Keys.onDownPressed: {
                            if (clipWin.selectedIdx + 1 < clipWin.filteredEntries.length) {
                                clipWin.selectedIdx++;
                                clipList.positionViewAtIndex(clipWin.selectedIdx, ListView.Contain);
                            }
                        }
                        Keys.onUpPressed: {
                            if (clipWin.selectedIdx > 0) {
                                clipWin.selectedIdx--;
                                clipList.positionViewAtIndex(clipWin.selectedIdx, ListView.Contain);
                            }
                        }
                        Keys.onReturnPressed: {
                            const list = clipWin.filteredEntries;
                            if (list.length > 0) {
                                const idx = Math.max(0, Math.min(clipWin.selectedIdx, list.length - 1));
                                clipWin.pickEntry(list[idx]);
                            }
                        }
                        Keys.onEnterPressed: Keys.returnPressed(event)

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            visible: clipSearch.text.length === 0
                            text: "Filter clipboard..."
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 13
                        }
                    }
                }
            }

            // Missing cliphist / wl-clipboard hint with one-click install
            Rectangle {
                visible: !clipWin.hasCliphist || !ShellState.hasWlCopy
                Layout.fillWidth: true
                Layout.fillHeight: !clipWin.hasCliphist
                Layout.preferredHeight: clipWin.hasCliphist ? (clipMissCol.implicitHeight + 20) : 0
                radius: Theme.radiusLarge
                color: Theme.surfaceContainerHigh

                Column {
                    id: clipMissCol
                    anchors.centerIn: parent
                    width: parent.width - 32
                    spacing: 8

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: !clipWin.hasCliphist ? "cliphist not installed yet" : "wl-clipboard not installed"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                    }

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        textFormat: Text.StyledText
                        text: !clipWin.hasCliphist
                            ? Theme.formatCode("Install `cliphist` & `wl-clipboard` and start `wl-paste --watch cliphist store` to enable history.")
                            : Theme.formatCode("Install `wl-clipboard` (`wl-copy` / `wl-paste`) to copy items and record clipboard history.")
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }

                    Rectangle {
                        readonly property var targetPkgs: !clipWin.hasCliphist ? ["cliphist", "wl-clipboard"] : ["wl-clipboard"]
                        readonly property bool isInst: ShellState.isInstallingPackage(targetPkgs[0])
                        readonly property bool canClick: ShellState.hasPkexecPacman && !ShellState.installingDep
                        visible: ShellState.hasPkexecPacman
                        anchors.horizontalCenter: parent.horizontalCenter
                        height: 32
                        width: clipInstRow.implicitWidth + 22
                        radius: 16
                        opacity: (ShellState.installingDep && !isInst) ? 0.5 : 1.0
                        color: isInst
                            ? Theme.surfaceContainerHighest
                            : (clipInstM.containsMouse ? Qt.lighter(Theme.primary, 1.06) : Theme.primary)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            id: clipInstRow
                            anchors.centerIn: parent
                            spacing: 6
                            Text {
                                text: parent.parent.isInst ? "󰑐" : "󰇚"
                                color: parent.parent.isInst ? Theme.fgSurface : Theme.fgPrimary
                                font.family: Theme.fontMono
                                font.pixelSize: 13
                            }
                            Text {
                                text: parent.parent.isInst
                                    ? "Installing…"
                                    : (!clipWin.hasCliphist ? "Install cliphist & wl-clipboard" : "Install wl-clipboard")
                                color: parent.parent.isInst ? Theme.fgSurface : Theme.fgPrimary
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                        }

                        MouseArea {
                            id: clipInstM
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: parent.canClick
                            cursorShape: parent.canClick ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: ShellState.installDependencies(
                                parent.targetPkgs,
                                !clipWin.hasCliphist ? "cliphist & wl-clipboard" : "wl-clipboard"
                            )
                        }
                    }
                }
            }

            // Clipboard entries list
            ListView {
                id: clipList
                visible: clipWin.hasCliphist
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 6
                model: clipWin.filteredEntries
                boundsBehavior: Flickable.StopAtBounds

                delegate: Rectangle {
                    id: clipRow
                    required property var modelData
                    required property int index
                    readonly property bool isSelected: index === clipWin.selectedIdx
                    readonly property bool showImg: Boolean(modelData.isImage && modelData.imagePath)
                    width: ListView.view.width
                    implicitHeight: showImg ? 116 : Math.min(64, entryTxt.implicitHeight + 20)
                    height: implicitHeight
                    radius: Theme.radiusMedium
                    color: isSelected
                        ? Theme.primaryContainer
                        : (itemM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)

                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    // Image preview row
                    RowLayout {
                        visible: showImg
                        anchors.fill: parent
                        anchors.margins: 8
                        spacing: 10

                        ClippingRectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: Theme.radiusSmall
                            color: Theme.surfaceContainer

                            Image {
                                anchors.fill: parent
                                source: modelData.imagePath || ""
                                fillMode: Image.PreserveAspectFit
                                asynchronous: true
                                smooth: true
                                mipmap: true
                            }
                        }

                        Text {
                            Layout.maximumWidth: 110
                            text: modelData.preview
                            wrapMode: Text.WordWrap
                            maximumLineCount: 3
                            elide: Text.ElideRight
                            color: clipRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }

                    // Text preview
                    Text {
                        id: entryTxt
                        visible: !showImg
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.margins: 12
                        text: modelData.preview
                        wrapMode: Text.WrapAnywhere
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        color: clipRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                    }

                    MouseArea {
                        id: itemM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onPositionChanged: mouse => {
                            const pt = mapToItem(null, mouse.x, mouse.y);
                            if (clipWin.lastMouseX < 0) {
                                clipWin.lastMouseX = pt.x;
                                clipWin.lastMouseY = pt.y;
                                return;
                            }
                            if (Math.abs(pt.x - clipWin.lastMouseX) > 1.5 || Math.abs(pt.y - clipWin.lastMouseY) > 1.5) {
                                clipWin.lastMouseX = pt.x;
                                clipWin.lastMouseY = pt.y;
                                clipWin.selectedIdx = clipRow.index;
                            }
                        }
                        onClicked: clipWin.pickEntry(modelData)
                    }
                }
            }
        }
    }
}
