import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"
import "topbar"

LayerWindow {
    id: topBar

    property string activeOverlay: ""
    signal toggleOverlay(string name)
    signal closeOverlay()

    layerVisible: true
    height: 34
    anchorTop: !Core.sideBySide
    anchorBottom: Core.sideBySide
    anchorLeft: true
    anchorRight: true
    exclusiveZone: 34
    layer: "top"
    keyboardFocus: "none"
    scope: "expressive-topbar"

    property string timeText: ""
    property string dateText: ""

    function updateClock() {
        const d = new Date();
        const use24 = Core.config && Core.config.use24hClock;
        let h = d.getHours();
        const m = String(d.getMinutes()).padStart(2, "0");
        if (use24) {
            timeText = String(h).padStart(2, "0") + ":" + m;
        } else {
            const ampm = h >= 12 ? "PM" : "AM";
            h = h % 12;
            if (h === 0) h = 12;
            timeText = h + ":" + m + " " + ampm;
        }
        const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        dateText = days[d.getDay()] + ", " + months[d.getMonth()] + " " + d.getDate();
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: topBar.updateClock()
    }

    // Android-style top-to-bottom contrast scrim (flipped bottom-to-top in --side-by-side mode)
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop {
                position: Core.sideBySide ? 1.0 : 0.0
                color: Theme.alpha(Theme.surface, Theme.darkMode ? 0.78 : 0.80)
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }
            GradientStop {
                position: Core.sideBySide ? 0.38 : 0.62
                color: Theme.alpha(Theme.surface, Theme.darkMode ? 0.42 : 0.44)
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }
            GradientStop {
                position: Core.sideBySide ? 0.0 : 1.0
                color: "transparent"
            }
        }
    }

    readonly property var allItemIds: ["clock", "pss", "workspaces", "media", "tray", "keyboard", "notifications", "status"]
    readonly property var topBarLeft: (Core.config && Core.config.topBarLeft !== undefined && Core.config.topBarLeft !== null) ? Core.config.topBarLeft : ["clock"]
    readonly property var topBarCenter: (Core.config && Core.config.topBarCenter !== undefined && Core.config.topBarCenter !== null) ? Core.config.topBarCenter : ["workspaces"]
    readonly property var topBarRight: (Core.config && Core.config.topBarRight !== undefined && Core.config.topBarRight !== null) ? Core.config.topBarRight : ["media", "tray", "keyboard", "notifications", "status"]
    readonly property int sectionSpacing: 8

    property bool layoutReady: false
    property bool reorderSpringActive: false
    property var slotTargets: ({})
    property var slotMap: ({})
    property string _lastLayoutKey: ""

    Timer {
        id: reorderSpringTimer
        interval: 520
        repeat: false
        onTriggered: topBar.reorderSpringActive = false
    }

    function arrayToJs(arr) {
        const out = [];
        if (!arr) return out;
        for (let i = 0; i < arr.length; i++) out.push(String(arr[i]));
        return out;
    }

    function itemInLayout(id) {
        const l = arrayToJs(topBarLeft);
        if (l.indexOf(id) >= 0) return true;
        const c = arrayToJs(topBarCenter);
        if (c.indexOf(id) >= 0) return true;
        const r = arrayToJs(topBarRight);
        return r.indexOf(id) >= 0;
    }

    function recomputeLayout(isReorder) {
        if (barCanvas.width <= 0) return;

        const left = arrayToJs(topBarLeft);
        const center = arrayToJs(topBarCenter);
        const right = arrayToJs(topBarRight);
        const key = left.join(",") + "|" + center.join(",") + "|" + right.join(",");

        if (layoutReady && (isReorder || key !== _lastLayoutKey)) {
            reorderSpringActive = true;
            reorderSpringTimer.restart();
        }
        _lastLayoutKey = key;

        const next = {};
        const prev = slotTargets || ({});
        const sp = sectionSpacing;

        function visibleWidth(id) {
            const s = slotMap[id];
            if (!s || !s.itemShown) return -1;
            const w = s.itemW;
            return w > 0 ? w : 0;
        }

        function measureSection(list) {
            let total = 0;
            let count = 0;
            for (let i = 0; i < list.length; i++) {
                const w = visibleWidth(list[i]);
                if (w > 0) {
                    if (count > 0) total += sp;
                    total += w;
                    count++;
                }
            }
            return total;
        }

        // Left section
        let lx = 0;
        for (let i = 0; i < left.length; i++) {
            const id = left[i];
            const w = visibleWidth(id);
            next[id] = lx;
            if (w > 0) lx += w + sp;
        }

        // Center section
        const centerW = measureSection(center);
        let cx = Math.round((barCanvas.width - centerW) / 2);
        for (let i = 0; i < center.length; i++) {
            const id = center[i];
            const w = visibleWidth(id);
            next[id] = cx;
            if (w > 0) cx += w + sp;
        }

        // Right section
        const rightW = measureSection(right);
        let rx = barCanvas.width - rightW;
        for (let i = 0; i < right.length; i++) {
            const id = right[i];
            const w = visibleWidth(id);
            next[id] = rx;
            if (w > 0) rx += w + sp;
        }

        // Keep removed items anchored at their last known x so they fade/scale out in place
        for (let i = 0; i < allItemIds.length; i++) {
            const id = allItemIds[i];
            if (next[id] === undefined) {
                next[id] = prev[id] !== undefined ? prev[id] : 0;
            }
        }

        slotTargets = next;

        if (!layoutReady) {
            Qt.callLater(function() {
                topBar.layoutReady = true;
            });
        }
    }

    onTopBarLeftChanged: recomputeLayout(true)
    onTopBarCenterChanged: recomputeLayout(true)
    onTopBarRightChanged: recomputeLayout(true)

    function componentForItem(itemId) {
        switch (itemId) {
        case "clock": return clockComp;
        case "pss": return pssComp;
        case "workspaces": return workspacesComp;
        case "media": return mediaComp;
        case "tray": return trayComp;
        case "keyboard": return keyboardComp;
        case "notifications": return notificationsComp;
        case "status": return statusComp;
        default: return null;
        }
    }

    Component {
        id: clockComp
        Rectangle {
            id: clockPill
            readonly property bool calOpen: topBar.activeOverlay === "calendar"
            Layout.preferredHeight: 26
            Layout.preferredWidth: clockRow.implicitWidth + 16
            radius: Theme.radiusPill
            color: calOpen
                ? Theme.primary
                : (clockMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            RowLayout {
                id: clockRow
                anchors.centerIn: parent
                spacing: 8

                Text {
                    text: topBar.timeText
                    color: clockPill.calOpen ? Theme.fgPrimary : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
                Text {
                    text: topBar.dateText
                    color: clockPill.calOpen ? Theme.alpha(Theme.fgPrimary, 0.85) : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }

            MouseArea {
                id: clockMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: topBar.toggleOverlay("calendar")
            }
        }
    }

    Component {
        id: pssComp
        Text {
            readonly property bool barShown: Core.stats && Number(Core.stats.pss || 0) > 0
            visible: barShown
            text: barShown
                ? ("PSS " + Number(Core.stats.pss).toFixed(1) + " MiB")
                : ""
            color: Theme.alpha(Theme.fgSurfaceVariant, 0.72)
            font.family: Theme.fontMono
            font.pixelSize: 10
        }
    }

    Component {
        id: workspacesComp
        TopBarCenterPill {}
    }

    Component {
        id: mediaComp
        TopBarMediaPill {
            barWin: topBar
        }
    }

    Component {
        id: trayComp
        TopBarTrayPill {}
    }

    Component {
        id: keyboardComp
        Rectangle {
            id: kbPill
            readonly property var umb: Core.umbriel || ({})
            readonly property bool shown: Boolean(umb.hasMultipleLayouts)
            readonly property bool barShown: opacity > 0.01 || Layout.preferredWidth > 1
            readonly property bool kbOpen: topBar.activeOverlay === "keyboard"
            visible: barShown
            opacity: shown ? 1.0 : 0.0
            scale: shown ? 1.0 : 0.75
            clip: true

            Layout.preferredWidth: shown ? Math.max(24, kbCodeTxt.implicitWidth + 10) : 0
            Layout.preferredHeight: 24
            radius: 12
            color: kbOpen
                ? Theme.primary
                : (kbBarMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")

            Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                id: kbCodeTxt
                anchors.centerIn: parent
                text: String(kbPill.umb.currentLayoutCode || "")
                color: kbPill.kbOpen ? Theme.fgPrimary : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Bold
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }

            MouseArea {
                id: kbBarMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onClicked: mouse => {
                    if (mouse.button === Qt.RightButton) Core.dispatch("umbriel.nextKeyboardLayout");
                    else topBar.toggleOverlay("keyboard");
                }
            }
        }
    }

    Component {
        id: notificationsComp
        Rectangle {
            id: bellPill
            readonly property var n: Core.notifications || ({})
            readonly property bool dnd: Boolean(n.dnd)
            readonly property int unreadCount: Number(n.count || 0)
            readonly property bool notifOpen: topBar.activeOverlay === "notifications"

            Layout.preferredWidth: 24
            Layout.preferredHeight: 24
            radius: 12
            color: notifOpen
                ? Theme.primary
                : (bellMouse.containsMouse ? Theme.alpha(Theme.surfaceContainerHigh, 0.75) : "transparent")
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            VectorIcon {
                anchors.centerIn: parent
                name: "bell"
                iconSize: 15
                color: bellPill.notifOpen ? Theme.fgPrimary : Theme.fgSurface
                accentColor: bellPill.notifOpen ? Theme.fgPrimary : Theme.primary
                stateDnd: bellPill.dnd
                stateUnread: bellPill.unreadCount > 0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on accentColor { ColorAnimation { duration: Motion.fast } }
            }

            MouseArea {
                id: bellMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: topBar.toggleOverlay("notifications")
            }
        }
    }

    Component {
        id: statusComp
        TopBarStatusPill {
            barWin: topBar
        }
    }

    Item {
        id: barCanvas
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 14

        onWidthChanged: topBar.recomputeLayout(false)
        Component.onCompleted: Qt.callLater(function() { topBar.recomputeLayout(false); })

        // Clicking empty space on the top bar closes any open shade
        MouseArea {
            anchors.fill: parent
            enabled: topBar.activeOverlay.length > 0
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            onClicked: topBar.closeOverlay()
        }

        // Persistent slots for all top bar items: reordering or moving between
        // left / center / right slides the existing item smoothly with spring physics.
        Repeater {
            model: topBar.allItemIds

            delegate: Item {
                id: slot
                required property string modelData
                readonly property bool inLayout: topBar.itemInLayout(modelData)
                readonly property var loaded: itemLoader.item
                readonly property bool itemShown: loaded
                    ? (loaded.barShown !== undefined ? Boolean(loaded.barShown) : true)
                    : false
                readonly property real itemW: {
                    if (!loaded) return 0;
                    const lw = loaded.Layout.preferredWidth;
                    if (lw >= 0) return lw;
                    return Math.max(0, loaded.implicitWidth);
                }
                readonly property real itemH: {
                    if (!loaded) return 0;
                    const lh = loaded.Layout.preferredHeight;
                    if (lh >= 0) return lh;
                    return Math.max(0, loaded.implicitHeight);
                }

                width: itemW
                height: itemH
                y: Math.round((barCanvas.height - height) / 2)
                x: (topBar.slotTargets && topBar.slotTargets[modelData] !== undefined)
                    ? topBar.slotTargets[modelData]
                    : 0
                opacity: inLayout ? 1.0 : 0.0
                scale: inLayout ? 1.0 : 0.72
                visible: inLayout || opacity > 0.01
                enabled: inLayout
                z: inLayout ? 1 : 0

                Behavior on x {
                    enabled: topBar.layoutReady && topBar.reorderSpringActive
                    SpringAnimation {
                        spring: Motion.morphSpring
                        damping: Motion.morphDamping
                        epsilon: 0.5
                    }
                }
                Behavior on opacity {
                    NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic }
                }
                Behavior on scale {
                    SpringAnimation {
                        spring: Motion.popSpring
                        damping: Motion.popDamping
                        epsilon: 0.01
                    }
                }

                onItemWChanged: topBar.recomputeLayout(false)
                onItemShownChanged: topBar.recomputeLayout(false)

                Component.onCompleted: {
                    const m = Object.assign({}, topBar.slotMap);
                    m[modelData] = slot;
                    topBar.slotMap = m;
                    Qt.callLater(function() { topBar.recomputeLayout(false); });
                }

                Loader {
                    id: itemLoader
                    width: slot.itemW
                    height: slot.itemH
                    sourceComponent: topBar.componentForItem(slot.modelData)
                    onLoaded: Qt.callLater(function() { topBar.recomputeLayout(false); })
                }
            }
        }
    }
}
