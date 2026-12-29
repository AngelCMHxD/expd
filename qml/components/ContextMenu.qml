import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"

// Reusable M3 Expressive Morphing Context Menu (System Tray DBusMenu + Dock/App right-click menus)
// Supports:
//  - Smooth morphing (x, y, height) when right-clicking another item while already open
//  - Nested submenus with directional horizontal slide transitions & Back button
//  - Checkmarks, icons, separators, disabled rows, keyboard Escape navigation
//  - Lazy unload on closedDone()
LayerWindow {
    id: menuWin

    property var rootItems: []
    property real anchorX: 0
    property real anchorY: 0
    property bool pointMode: false
    property bool fromBottom: Core.sideBySide
    property string menuKind: "tray" // "tray" or "custom"
    property string trayService: ""
    property string trayMenuPath: ""
    property bool active: false

    signal itemTriggered(var entry)
    signal requestClose()
    signal closedDone()

    property var menuStack: [] // array of item arrays
    property var outgoingItems: []
    property bool inSlide: false
    property real slideT: 1.0
    property int subSlideDir: 1
    property bool morphEnabled: false

    readonly property var currentItems: menuStack.length === 0 ? rootItems : menuStack[menuStack.length - 1]

    function startMenuSlide(prevList, dir) {
        morphSlideAnim.stop();
        subSlideDir = dir;
        outgoingItems = prevList || [];
        inSlide = outgoingItems.length > 0;
        slideT = 0.0;
        morphSlideAnim.start();
    }

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    marginTop: fromBottom ? 0 : 34
    marginBottom: fromBottom ? 34 : 0
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: active ? "ondemand" : "none"
    maskEnabled: !active
    scope: "expressive-menu"

    Timer {
        id: openTrigger
        interval: 16
        onTriggered: {
            menuWin.morphEnabled = true;
            menuCard.state = "open";
        }
    }

    property bool _closedEmitted: false

    function finishClose() {
        if (_closedEmitted || active) return;
        _closedEmitted = true;
        openTrigger.stop();
        closeGuardTimer.stop();
        layerVisible = false;
        closedDone();
    }

    Timer {
        id: closeGuardTimer
        interval: 260
        onTriggered: {
            if (!menuWin.active) {
                menuWin.finishClose();
            }
        }
    }

    function openMenu(opts) {
        closeGuardTimer.stop();
        const wasOpen = active && menuCard.state === "open";
        const prevX = anchorX;
        const prevList = currentItems;
        const nextItems = (opts.items && opts.items.length !== undefined) ? opts.items : [];
        menuStack = [];
        menuKind = opts.kind || "tray";
        trayService = opts.service || "";
        trayMenuPath = opts.menuPath || "";
        fromBottom = (opts.fromBottom !== undefined) ? opts.fromBottom : Core.sideBySide;
        pointMode = Boolean(opts.point);
        anchorX = opts.x || 0;
        anchorY = opts.y || 0;
        rootItems = nextItems;
        active = true;

        if (wasOpen) {
            startMenuSlide(prevList, anchorX >= prevX ? 1 : -1);
        } else {
            morphSlideAnim.stop();
            outgoingItems = [];
            inSlide = false;
            slideT = 1.0;
            openTrigger.restart();
        }
    }

    function closeMenu() {
        openTrigger.stop();
        active = false;
        if (menuCard.state === "open") {
            menuCard.state = "closed";
            closeGuardTimer.restart();
        } else {
            Qt.callLater(menuWin.finishClose);
        }
    }

    Component.onCompleted: {
        if (active) openTrigger.restart();
    }

    Item {
        id: rootArea
        anchors.fill: parent
        focus: true

        Keys.onEscapePressed: {
            if (menuWin.menuStack.length > 0) {
                const prevList = menuWin.currentItems;
                menuWin.menuStack = menuWin.menuStack.slice(0, menuWin.menuStack.length - 1);
                menuWin.startMenuSlide(prevList, -1);
            } else {
                menuWin.requestClose();
            }
        }

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: menuWin.requestClose()
        }

        readonly property real targetW: 232
        readonly property real targetH: Math.max(44, Math.min(rootArea.height - 24, menuCol.implicitHeight + 12))
        // Pointer-anchored mode (desktop right-click): open toward free space, flip at edges
        readonly property bool openLeft: menuWin.pointMode && (menuWin.anchorX + targetW + 10 > rootArea.width)
        readonly property bool openUp: menuWin.pointMode && (menuWin.anchorY + targetH + 10 > rootArea.height)
        readonly property bool fromBottomEff: menuWin.pointMode ? openUp : menuWin.fromBottom
        readonly property real targetX: menuWin.pointMode
            ? Math.max(10, openLeft ? (menuWin.anchorX - targetW) : menuWin.anchorX)
            : Math.max(10, Math.min(rootArea.width - targetW - 10,
                menuWin.anchorX > 0 ? (menuWin.anchorX - targetW / 2) : (rootArea.width - targetW - 16)))
        readonly property real targetY: menuWin.pointMode
            ? Math.max(8, openUp ? (menuWin.anchorY - targetH) : menuWin.anchorY)
            : (menuWin.fromBottom
                ? Math.max(8, rootArea.height - targetH - 6)
                : 6)

        Rectangle {
            id: menuCard
            x: rootArea.targetX
            y: rootArea.targetY
            width: rootArea.targetW
            height: rootArea.targetH
            radius: 18
            color: Theme.glassSurfaceHigh
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            Behavior on x {
                enabled: menuWin.morphEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on y {
                enabled: menuWin.morphEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }
            Behavior on height {
                enabled: menuWin.morphEnabled
                SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 }
            }

            transformOrigin: menuWin.pointMode
                ? (rootArea.openUp
                    ? (rootArea.openLeft ? Item.BottomRight : Item.BottomLeft)
                    : (rootArea.openLeft ? Item.TopRight : Item.TopLeft))
                : (menuWin.fromBottom ? Item.Bottom : Item.Top)
            state: "closed"
            opacity: 0.0
            scale: 0.88
            transform: Translate { id: menuTranslate; y: rootArea.fromBottomEff ? 8 : -8 }

            states: [
                State {
                    name: "open"
                    PropertyChanges { target: menuCard; opacity: 1.0; scale: 1.0 }
                    PropertyChanges { target: menuTranslate; y: 0 }
                },
                State {
                    name: "closed"
                    PropertyChanges { target: menuCard; opacity: 0.0; scale: 0.88 }
                    PropertyChanges { target: menuTranslate; y: rootArea.fromBottomEff ? 8 : -8 }
                }
            ]

            transitions: [
                Transition {
                    from: "closed"; to: "open"
                    ParallelAnimation {
                        NumberAnimation { target: menuCard; property: "opacity"; from: 0.0; to: 1.0; duration: 45; easing.type: Easing.OutQuad }
                        SpringAnimation { target: menuCard; property: "scale"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                        SpringAnimation { target: menuTranslate; property: "y"; spring: 8.5; damping: 0.42; epsilon: 0.004 }
                    }
                },
                Transition {
                    from: "open"; to: "closed"
                    SequentialAnimation {
                        ParallelAnimation {
                            NumberAnimation { target: menuCard; property: "opacity"; duration: 100; easing.type: Easing.OutQuad }
                            NumberAnimation { target: menuCard; property: "scale"; duration: 110; easing.type: Easing.InCubic }
                            NumberAnimation { target: menuTranslate; property: "y"; duration: 110; easing.type: Easing.InCubic }
                        }
                        ScriptAction {
                            script: {
                                if (!menuWin.active) menuWin.finishClose();
                            }
                        }
                    }
                }
            ]

            SequentialAnimation {
                id: morphSlideAnim
                NumberAnimation {
                    target: menuWin
                    property: "slideT"
                    from: 0.0
                    to: 1.0
                    duration: 200
                    easing.type: Easing.OutCubic
                }
                ScriptAction {
                    script: {
                        menuWin.inSlide = false;
                        menuWin.outgoingItems = [];
                        menuWin.slideT = 1.0;
                    }
                }
            }

            MouseArea { anchors.fill: parent }

            Flickable {
                id: menuFlick
                anchors.fill: parent
                anchors.margins: 6
                contentHeight: menuCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                // Outgoing menu ghost sliding out in sync with incoming menu
                ColumnLayout {
                    width: parent.width
                    spacing: 2
                    visible: menuWin.inSlide
                    opacity: 1.0 - 0.75 * menuWin.slideT
                    transform: Translate { x: -menuWin.subSlideDir * menuWin.slideT * menuFlick.width }

                    Repeater {
                        model: menuWin.inSlide ? menuWin.outgoingItems : []
                        delegate: Item {
                            required property var modelData
                            readonly property bool isVisible: modelData.visible !== false
                            readonly property bool isSep: Boolean(modelData.isSeparator)
                            visible: isVisible
                            Layout.fillWidth: true
                            Layout.preferredHeight: isVisible ? (isSep ? 9 : 34) : 0

                            Rectangle {
                                visible: isSep
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left; anchors.right: parent.right
                                anchors.leftMargin: 10; anchors.rightMargin: 10
                                height: 1; color: Theme.glassBorder
                            }
                            Text {
                                visible: !isSep
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left; anchors.right: parent.right
                                anchors.leftMargin: 10; anchors.rightMargin: 10
                                text: modelData.label || ""
                                elide: Text.ElideRight
                                color: modelData.danger ? Theme.error : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                            }
                        }
                    }
                }

                ColumnLayout {
                    id: menuCol
                    width: parent.width
                    spacing: 2
                    opacity: menuWin.inSlide ? (0.35 + 0.65 * menuWin.slideT) : 1.0
                    transform: Translate {
                        x: menuWin.inSlide ? (menuWin.subSlideDir * (1.0 - menuWin.slideT) * menuFlick.width) : 0
                    }

                    // Back button when inside a submenu
                    Rectangle {
                        visible: menuWin.menuStack.length > 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: 34
                        radius: 11
                        color: backM.containsMouse ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            spacing: 8

                            Text { text: "󰁍"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 14 }
                            Text {
                                Layout.fillWidth: true
                                text: "Back"
                                color: Theme.primary
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }
                        }

                        MouseArea {
                            id: backM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                const prevList = menuWin.currentItems;
                                menuWin.menuStack = menuWin.menuStack.slice(0, menuWin.menuStack.length - 1);
                                menuWin.startMenuSlide(prevList, -1);
                            }
                        }
                    }

                    // Menu items
                    Repeater {
                        model: menuWin.currentItems

                        delegate: Item {
                            id: entryWrap
                            required property var modelData
                            readonly property bool isVisible: modelData.visible !== false
                            readonly property bool isSep: Boolean(modelData.isSeparator)
                            readonly property bool isEnabled: modelData.enabled !== false
                            readonly property bool hasSub: Boolean(modelData.children && modelData.children.length > 0)
                            readonly property bool isChecked: modelData.toggleState === 1 || Boolean(modelData.checked)
                            readonly property string glyph: modelData.glyph || ""
                            readonly property string iconName: modelData.iconName || ""
                            readonly property bool isDanger: Boolean(modelData.danger)

                            visible: isVisible
                            Layout.fillWidth: true
                            Layout.preferredHeight: isVisible ? (isSep ? 9 : 34) : 0

                            // Separator
                            Rectangle {
                                visible: entryWrap.isSep
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                height: 1
                                color: Theme.glassBorder
                            }

                            // Action row
                            Rectangle {
                                visible: !entryWrap.isSep
                                anchors.fill: parent
                                radius: 11
                                color: (entryWrap.isEnabled && entryM.containsMouse)
                                    ? (entryWrap.isDanger ? Theme.alpha(Theme.error, 0.20) : Theme.surfaceContainerHighest)
                                    : Theme.alpha(entryWrap.isDanger ? Theme.error : Theme.surfaceContainerHighest, 0.0)
                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 10
                                    spacing: 8

                                    Item {
                                        Layout.preferredWidth: 16
                                        Layout.preferredHeight: 16
                                        visible: entryWrap.isChecked || entryWrap.glyph.length > 0 || entryWrap.iconName.length > 0

                                        Text {
                                            visible: entryWrap.isChecked
                                            anchors.centerIn: parent
                                            text: "󰄬"
                                            color: Theme.primary
                                            font.family: Theme.fontMono
                                            font.pixelSize: 14
                                        }

                                        Text {
                                            visible: !entryWrap.isChecked && entryWrap.glyph.length > 0
                                            anchors.centerIn: parent
                                            text: entryWrap.glyph
                                            color: entryWrap.isDanger ? Theme.error : Theme.fgSurfaceVariant
                                            font.family: Theme.fontMono
                                            font.pixelSize: 14
                                        }

                                        Image {
                                            visible: !entryWrap.isChecked && entryWrap.glyph.length === 0 && entryWrap.iconName.length > 0 && status === Image.Ready
                                            anchors.centerIn: parent
                                            width: 14
                                            height: 14
                                            sourceSize.width: 28
                                            sourceSize.height: 28
                                            asynchronous: true
                                            smooth: true
                                            mipmap: true
                                            source: entryWrap.iconName.length > 0
                                                ? ("image://expressive/icon/" + encodeURIComponent(entryWrap.iconName))
                                                : ""
                                        }
                                    }

                                    Text {
                                        Layout.fillWidth: true
                                        elide: Text.ElideRight
                                        text: String(entryWrap.modelData.label || "").replace(/_/g, "").replace(/&/g, "")
                                        color: !entryWrap.isEnabled
                                            ? Theme.alpha(Theme.fgSurfaceVariant, 0.5)
                                            : (entryWrap.isDanger ? Theme.error : Theme.fgSurface)
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                        font.weight: Font.Medium
                                    }

                                    Text {
                                        visible: entryWrap.hasSub
                                        text: "󰅂"
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 13
                                    }
                                }

                                MouseArea {
                                    id: entryM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: entryWrap.isEnabled
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        if (entryWrap.hasSub) {
                                            const prevList = menuWin.currentItems;
                                            const next = menuWin.menuStack.slice();
                                            next.push(entryWrap.modelData.children);
                                            menuWin.menuStack = next;
                                            menuWin.startMenuSlide(prevList, 1);
                                        } else {
                                            if (menuWin.menuKind === "tray") {
                                                Core.dispatch("tray.invokeMenuItem", {
                                                    service: menuWin.trayService,
                                                    menuPath: menuWin.trayMenuPath,
                                                    id: entryWrap.modelData.id
                                                });
                                            } else {
                                                menuWin.itemTriggered(entryWrap.modelData);
                                            }
                                            menuWin.requestClose();
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Empty fallback
                    Text {
                        visible: !menuWin.currentItems || menuWin.currentItems.length === 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: 32
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        text: "No menu actions"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                }
            }
        }
    }
}
