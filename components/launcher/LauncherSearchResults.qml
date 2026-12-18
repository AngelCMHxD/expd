import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import "../../theme"
import "../../services"
import ".."

Item {
    id: searchListWrap
    required property var launcher
    required property var resultsModel
    property alias list: searchList

    function scrollToY(nextY) {
        searchScrollAnim.stop();
        searchScrollAnim.to = nextY;
        searchScrollAnim.start();
    }
    readonly property bool shown: searchListWrap.launcher.isSearchMode
    visible: opacity > 0.01
    opacity: shown ? 1.0 : 0.0
    anchors.fill: parent
    anchors.rightMargin: 6
    clip: true

    transform: Translate {
        y: searchListWrap.shown ? 0 : 14
        Behavior on y { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
    }
    Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }

    // Standalone highlight pill (never rides moving delegates or causes ListView auto-scroll)
    Rectangle {
        id: searchHighlight
        readonly property bool active: searchListWrap.resultsModel.count > 0 && searchListWrap.launcher.selectedIdx >= 0 && searchListWrap.launcher.selectedIdx < searchListWrap.resultsModel.count
        visible: opacity > 0.01
        opacity: active ? 1.0 : 0.0
        scale: active ? 1.0 : 0.94
        readonly property bool firstIsCalc: searchListWrap.resultsModel.count > 0 && searchListWrap.resultsModel.get(0).kind === "calc"
        property real animY: {
            if (searchListWrap.launcher.selectedIdx <= 0) return 0;
            return (firstIsCalc ? 62 : 54) + (searchListWrap.launcher.selectedIdx - 1) * 54;
        }
        Behavior on animY { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
        Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
        Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 } }

        x: 0
        y: animY - searchList.contentY
        width: searchList.width - 8
        height: (searchListWrap.launcher.selectedIdx === 0 && firstIsCalc) ? 58 : 50
        radius: Theme.radiusMedium
        color: Theme.alpha(Theme.primaryContainer, 0.9)
    }

    NumberAnimation {
        id: searchScrollAnim
        target: searchList
        property: "contentY"
        duration: 150
        easing.type: Easing.OutCubic
    }

    ListView {
        id: searchList
        anchors.fill: parent
        spacing: 4
        model: searchListWrap.resultsModel
        currentIndex: -1
        highlightFollowsCurrentItem: false
        boundsBehavior: Flickable.StopAtBounds

    add: Transition {
        ParallelAnimation {
            NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: 140; easing.type: Easing.OutCubic }
            NumberAnimation { property: "scale"; from: 0.90; to: 1.0; duration: 200; easing.type: Easing.OutBack; easing.overshoot: 1.15 }
            NumberAnimation { property: "x"; from: -10; to: 0; duration: 180; easing.type: Easing.OutCubic }
        }
    }
    remove: Transition {
        ParallelAnimation {
            NumberAnimation { property: "opacity"; to: 0.0; duration: 100; easing.type: Easing.InCubic }
            NumberAnimation { property: "scale"; to: 0.92; duration: 100; easing.type: Easing.InCubic }
        }
    }
    move: Transition {
        NumberAnimation { properties: "x,y"; duration: 200; easing.type: Easing.OutCubic }
    }
    displaced: Transition {
        NumberAnimation { properties: "x,y"; duration: 200; easing.type: Easing.OutCubic }
    }

    ScrollBar.vertical: ScrollBar {
        policy: ScrollBar.AsNeeded
        width: 5
        contentItem: Rectangle { implicitWidth: 5; radius: 3; color: Theme.primary; opacity: 0.75 }
        background: Item {}
    }

    delegate: Rectangle {
        id: sRow
        required property string kind
        required property string itemId
        required property string titleHtml
        required property string subtitle
        required property string badge
        required property string iconSource
        required property string iconGlyph
        required property int index
        readonly property bool isSelected: index === searchListWrap.launcher.selectedIdx
        readonly property bool isCalc: kind === "calc"

        width: searchList.width - 8
        height: isCalc ? 58 : 50
        radius: Theme.radiusMedium
        color: isSelected
            ? "transparent"
            : (isCalc
                ? Theme.alpha(Theme.surfaceContainerHigh, 0.9)
                : (sRowM.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent"))
        border.width: isCalc ? 1 : 0
        border.color: Theme.alpha(Theme.primary, 0.35)
        scale: sRowM.pressed ? 0.97 : 1.0
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 12

            // App image or glyph icon badge
            AppIcon {
                Layout.preferredWidth: 32
                Layout.preferredHeight: 32
                source: sRow.iconSource
                glyph: sRow.iconGlyph
                useMonoGlyph: sRow.kind !== "app"
                selected: sRow.isSelected
                badgeRadius: 10
                fontPixelSize: sRow.kind === "app" ? 15 : 16
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1

                // Per-digit animated calculator display (prefix/suffix diff + smooth Row.move)
                Row {
                    id: calcDigitsRow
                    visible: sRow.isCalc
                    Layout.fillWidth: true
                    spacing: 0
                    readonly property string displayStr: sRow.itemId.length > 0 ? sRow.itemId : "…"

                    move: Transition {
                        NumberAnimation { properties: "x"; duration: 160; easing.type: Easing.OutCubic }
                    }

                    ListModel { id: digitModel }

                    function syncDigits(str) {
                        const next = String(str || "…");
                        let cur = "";
                        for (let i = 0; i < digitModel.count; i++) cur += digitModel.get(i).ch;
                        if (cur === next) return;

                        // Longest common prefix
                        let pre = 0;
                        const minLen = Math.min(cur.length, next.length);
                        while (pre < minLen && cur.charAt(pre) === next.charAt(pre)) pre++;

                        // Longest common suffix (not overlapping prefix)
                        let suf = 0;
                        while (suf < (minLen - pre)
                            && cur.charAt(cur.length - 1 - suf) === next.charAt(next.length - 1 - suf)) {
                            suf++;
                        }

                        const oldMidLen = cur.length - pre - suf;
                        const newMidLen = next.length - pre - suf;
                        const sharedMid = Math.min(oldMidLen, newMidLen);

                        // 1. Update overlapping middle characters in-place
                        for (let i = 0; i < sharedMid; i++) {
                            digitModel.setProperty(pre + i, "ch", next.charAt(pre + i));
                        }
                        // 2. Remove excess middle characters (suffix slides left)
                        if (oldMidLen > newMidLen) {
                            digitModel.remove(pre + sharedMid, oldMidLen - newMidLen);
                        }
                        // 3. Insert new middle characters (suffix slides right to make room)
                        for (let i = sharedMid; i < newMidLen; i++) {
                            digitModel.insert(pre + i, { ch: next.charAt(pre + i) });
                        }
                    }

                    onDisplayStrChanged: syncDigits(displayStr)
                    Component.onCompleted: syncDigits(displayStr)

                    Repeater {
                        model: digitModel

                        delegate: Text {
                            id: digitTxt
                            required property string ch
                            property bool initialized: false

                            text: ch
                            color: sRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 16
                            font.weight: Font.Bold
                            transformOrigin: Item.Center
                            transform: Translate { id: digitSlide; y: 0 }
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            onChChanged: {
                                if (initialized) digitTickAnim.restart();
                            }
                            Component.onCompleted: {
                                initialized = true;
                                digitTickAnim.restart();
                            }

                            ParallelAnimation {
                                id: digitTickAnim
                                NumberAnimation { target: digitSlide; property: "y"; from: 6; to: 0; duration: 150; easing.type: Easing.OutCubic }
                                NumberAnimation { target: digitTxt; property: "opacity"; from: 0.25; to: 1.0; duration: 140; easing.type: Easing.OutCubic }
                                SpringAnimation { target: digitTxt; property: "scale"; from: 0.82; to: 1.0; spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.005 }
                            }
                        }
                    }
                }

                Text {
                    id: sTitleTxt
                    visible: !sRow.isCalc
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    textFormat: Text.RichText
                    text: sRow.titleHtml
                    color: sRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }

                Text {
                    Layout.fillWidth: true
                    visible: sRow.subtitle.length > 0
                    elide: Text.ElideRight
                    text: sRow.subtitle
                    color: sRow.isSelected ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }

            Rectangle {
                Layout.preferredHeight: 20
                Layout.preferredWidth: sBadgeTxt.implicitWidth + 12
                radius: 10
                color: sRow.isSelected ? Theme.alpha(Theme.primary, 0.22) : Theme.alpha(Theme.surfaceContainerHighest, 0.85)
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Text {
                    id: sBadgeTxt
                    anchors.centerIn: parent
                    text: sRow.badge
                    color: sRow.isSelected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.Bold
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }
        }

        MouseArea {
            id: sRowM
            anchors.fill: parent
            hoverEnabled: true
            preventStealing: sRow.kind === "app" && Boolean(pressedButtons & Qt.LeftButton)
            cursorShape: Qt.PointingHandCursor
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            property real pressX: 0
            property real pressY: 0
            property bool dragStarted: false

            onPressed: mouse => {
                if (mouse.button === Qt.LeftButton && sRow.kind === "app") {
                    pressX = mouse.x;
                    pressY = mouse.y;
                    dragStarted = false;
                }
            }
            onPositionChanged: mouse => {
                if (sRow.kind === "app" && (mouse.buttons & Qt.LeftButton) && !dragStarted) {
                    if (Math.hypot(mouse.x - pressX, mouse.y - pressY) >= 8) {
                        dragStarted = true;
                        const app = searchListWrap.launcher.appLookup[sRow.itemId];
                        searchListWrap.launcher.beginAppDrag(sRow.itemId, app ? (app.name || sRow.itemId) : sRow.itemId, sRow.iconSource);
                        return;
                    }
                }
                const pt = mapToItem(null, mouse.x, mouse.y);
                if (searchListWrap.launcher.lastMouseX < 0) { searchListWrap.launcher.lastMouseX = pt.x; searchListWrap.launcher.lastMouseY = pt.y; return; }
                if (Math.abs(pt.x - searchListWrap.launcher.lastMouseX) > 1.5 || Math.abs(pt.y - searchListWrap.launcher.lastMouseY) > 1.5) {
                    searchListWrap.launcher.lastMouseX = pt.x;
                    searchListWrap.launcher.lastMouseY = pt.y;
                    searchListWrap.launcher.selectedIdx = sRow.index;
                }
            }
            onClicked: mouse => {
                if (dragStarted) { dragStarted = false; return; }
                if (mouse.button === Qt.RightButton && sRow.kind === "app") {
                    const pt = sRow.mapToItem(null, mouse.x, mouse.y);
                    const app = searchListWrap.launcher.appLookup[sRow.itemId];
                    ShellState.openAppMenu(sRow.itemId, app ? (app.name || sRow.itemId) : sRow.itemId, pt.x, pt.y, false);
                } else {
                    searchListWrap.launcher.activateSearchItem(sRow.index);
                }
            }
        }
    }
}
}
