import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"
import "topbar"
import "plugins"

LayerWindow {
    id: topBar

    property string activeOverlay: ""
    signal toggleOverlay(string name)
    signal toggleMediaVolume(real anchorX)
    signal closeOverlay()
    signal openPluginPopup(string slotRef, string popupUrl, var api, real anchorX, int reloadSeq)
    signal togglePluginPopup(string slotRef, string popupUrl, var api, real anchorX, int reloadSeq)
    signal tooltipRequested(string text, real anchorX, bool fromBottom, int barH)
    signal tooltipDismissed(bool immediate)

    readonly property var cfg: Core.config || ({})
    readonly property int barHeight: cfg.barHeight !== undefined ? Number(cfg.barHeight) : 34
    readonly property int barEdgeMargin: cfg.barEdgeMargin !== undefined ? Number(cfg.barEdgeMargin) : 14
    readonly property bool isBottomBar: Core.sideBySide || String(cfg.barPosition || "top") === "bottom"
    readonly property string barBgStyle: String(cfg.barBgStyle || "gradient")
    readonly property real barBgOpacity: cfg.barBgOpacity !== undefined ? Number(cfg.barBgOpacity) : 0.80
    readonly property real barPillOpacity: cfg.barPillOpacity !== undefined ? Number(cfg.barPillOpacity) : 1.0
    readonly property int barPillRadius: (cfg.barPillRadius !== undefined && Number(cfg.barPillRadius) >= 0) ? Number(cfg.barPillRadius) : Theme.radiusPill
    readonly property int barPillBorderWidth: cfg.barPillBorderWidth !== undefined ? Number(cfg.barPillBorderWidth) : 1
    readonly property string barPillSurfaceMode: String(cfg.barPillSurfaceMode || "default")
    readonly property var barPillOverrides: (cfg.barPillOverrides && typeof cfg.barPillOverrides === "object") ? cfg.barPillOverrides : ({})

    function pillOverride(id) {
        const o = barPillOverrides ? barPillOverrides[id] : null;
        return (o && typeof o === "object") ? o : ({});
    }

    function pillSurface(id, defaultMode) {
        const o = pillOverride(id);
        if (o.surface && String(o.surface).length > 0) return String(o.surface);
        if (barPillSurfaceMode === "filled") return "filled";
        if (barPillSurfaceMode === "border") return "border";
        return defaultMode;
    }

    function pillBorderWidth(id, defaultMode) {
        const s = pillSurface(id, defaultMode);
        if (s === "none") return 0;
        const o = pillOverride(id);
        if (o.border_width !== undefined && Number(o.border_width) >= 0) return Number(o.border_width);
        return barPillBorderWidth;
    }

    function pillBgToneColor(tone) {
        switch (tone) {
        case "surface": return Theme.surfaceContainer;
        case "primary": return Theme.primary;
        case "primaryContainer": return Theme.primaryContainer;
        case "secondary": return Theme.secondary;
        case "secondaryContainer": return Theme.secondaryContainer;
        case "tertiary": return Theme.tertiary;
        default: return "";
        }
    }

    function pillBgColor(id, defaultColor, defaultMode) {
        const s = pillSurface(id, defaultMode);
        if (s === "none" || s === "border") return Theme.alpha(Theme.surfaceContainerHigh, 0.0);
        const o = pillOverride(id);
        const tone = o.bg_tone ? String(o.bg_tone) : "";
        if (tone.length > 0) {
            const c = pillBgToneColor(tone);
            if (c !== "") return Theme.alpha(c, barPillOpacity);
        }
        if (defaultMode === "none" && defaultColor === "transparent") {
            return Theme.alpha(Theme.surfaceContainer, (Theme.darkMode ? 0.62 : 0.74) * barPillOpacity);
        }
        return defaultColor;
    }

    function pillBorderColor(id, defaultColor, defaultMode) {
        const o = pillOverride(id);
        const tone = o.bg_tone ? String(o.bg_tone) : "";
        if (tone.length > 0 && pillSurface(id, defaultMode) === "border") {
            const c = pillBgToneColor(tone);
            if (c !== "") return Theme.alpha(c, 0.75);
        }
        return defaultColor;
    }

    function pillFgColor(id, fallbackColor, defaultMode) {
        const s = pillSurface(id, defaultMode);
        if (s !== "filled") return fallbackColor;
        const o = pillOverride(id);
        const tone = o.bg_tone ? String(o.bg_tone) : "";
        switch (tone) {
        case "primary": return Theme.fgPrimary;
        case "primaryContainer": return Theme.fgPrimaryContainer;
        case "secondary": return Theme.surface;
        case "secondaryContainer": return Theme.fgSecondaryContainer;
        case "tertiary": return Theme.surface;
        default: return fallbackColor;
        }
    }
    readonly property bool clockShowSeconds: Boolean(cfg.clockShowSeconds)
    readonly property bool clockShowDate: cfg.clockShowDate !== undefined ? Boolean(cfg.clockShowDate) : true
    readonly property string clockDateFormat: String(cfg.clockDateFormat || "short")
    readonly property string clockStrftime: String(cfg.clockStrftime || "")
    readonly property bool clockCustomActive: clockDateFormat === "custom" && clockStrftime.trim().length > 0
    readonly property bool clockCustomHasTime: clockCustomActive && /%(H|I|k|l|M|S|T|R|r)/.test(clockStrftime)

    layerVisible: true
    height: barHeight + (barBgStyle === "floating" ? 8 : 0)
    anchorTop: !isBottomBar
    anchorBottom: isBottomBar
    anchorLeft: true
    anchorRight: true
    exclusiveZone: height
    layer: "top"
    keyboardFocus: "none"
    scope: "expressive-topbar"

    property string timeText: ""
    property string timePrefix: ""
    property string timeSec: ""
    property string timeSuffix: ""
    property string dateText: ""

    function formatStrftime(d, fmt) {
        const shortDays = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const fullDays = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        const shortMonths = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        const fullMonths = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        const pad2 = n => String(n).padStart(2, "0");
        const H = d.getHours();
        const I = (H % 12) === 0 ? 12 : (H % 12);
        const M = d.getMinutes();
        const S = d.getSeconds();
        const dd = d.getDate();
        const mm = d.getMonth() + 1;
        const yyyy = d.getFullYear();
        const ampm = H >= 12 ? "PM" : "AM";
        const startOfYear = new Date(yyyy, 0, 1);
        const doy = Math.floor((d - startOfYear) / 86400000) + 1;
        const map = {
            "%%": "%",
            "%Y": String(yyyy),
            "%y": pad2(yyyy % 100),
            "%m": pad2(mm),
            "%d": pad2(dd),
            "%e": String(dd),
            "%H": pad2(H),
            "%I": pad2(I),
            "%k": String(H),
            "%l": String(I),
            "%M": pad2(M),
            "%S": pad2(S),
            "%p": ampm,
            "%P": ampm.toLowerCase(),
            "%a": shortDays[d.getDay()],
            "%A": fullDays[d.getDay()],
            "%b": shortMonths[d.getMonth()],
            "%h": shortMonths[d.getMonth()],
            "%B": fullMonths[d.getMonth()],
            "%w": String(d.getDay()),
            "%u": String(d.getDay() === 0 ? 7 : d.getDay()),
            "%j": String(doy).padStart(3, "0"),
            "%F": yyyy + "-" + pad2(mm) + "-" + pad2(dd),
            "%T": pad2(H) + ":" + pad2(M) + ":" + pad2(S),
            "%R": pad2(H) + ":" + pad2(M),
            "%r": pad2(I) + ":" + pad2(M) + ":" + pad2(S) + " " + ampm,
            "%n": "\n",
            "%t": "\t"
        };
        return fmt.replace(/%[YymdeHIklMSpPaAbhBwuFjTRrn%]/g, tok => map[tok] !== undefined ? map[tok] : tok);
    }

    function updateClock() {
        const d = new Date();
        const use24 = cfg.use24hClock;
        let h = d.getHours();
        const m = String(d.getMinutes()).padStart(2, "0");
        const s = String(d.getSeconds()).padStart(2, "0");
        const secPart = clockShowSeconds ? (":" + s) : "";
        if (use24) {
            const hm = String(h).padStart(2, "0") + ":" + m;
            timePrefix = clockShowSeconds ? (hm + ":") : hm;
            timeSec = clockShowSeconds ? s : "";
            timeSuffix = "";
            timeText = hm + secPart;
        } else {
            const ampm = h >= 12 ? "PM" : "AM";
            h = h % 12;
            if (h === 0) h = 12;
            const hm = h + ":" + m;
            timePrefix = clockShowSeconds ? (hm + ":") : hm;
            timeSec = clockShowSeconds ? s : "";
            timeSuffix = " " + ampm;
            timeText = hm + secPart + " " + ampm;
        }
        const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        const dd = String(d.getDate()).padStart(2, "0");
        const mm = String(d.getMonth() + 1).padStart(2, "0");
        if (clockCustomActive) {
            dateText = formatStrftime(d, clockStrftime);
        } else if (clockDateFormat === "numeric") {
            dateText = dd + "/" + mm + "/" + d.getFullYear();
        } else if (clockDateFormat === "iso") {
            dateText = d.getFullYear() + "-" + mm + "-" + dd;
        } else if (clockDateFormat === "weekday") {
            dateText = days[d.getDay()];
        } else {
            dateText = days[d.getDay()] + ", " + months[d.getMonth()] + " " + d.getDate();
        }
    }

    onClockShowSecondsChanged: updateClock()
    onClockDateFormatChanged: updateClock()
    onClockStrftimeChanged: updateClock()

    Timer {
        interval: 1000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: topBar.updateClock()
    }

    // Bar background: gradient scrim (default), solid, floating, or transparent
    Rectangle {
        visible: topBar.barBgStyle === "gradient"
        anchors.fill: parent
        gradient: Gradient {
            GradientStop {
                position: topBar.isBottomBar ? 1.0 : 0.0
                color: Theme.alpha(Theme.surface, topBar.barBgOpacity)
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }
            GradientStop {
                position: topBar.isBottomBar ? 0.38 : 0.62
                color: Theme.alpha(Theme.surface, topBar.barBgOpacity * 0.54)
                Behavior on color { ColorAnimation { duration: Motion.medium } }
            }
            GradientStop {
                position: topBar.isBottomBar ? 0.0 : 1.0
                color: "transparent"
            }
        }
    }

    Rectangle {
        visible: topBar.barBgStyle === "solid"
        anchors.fill: parent
        color: Theme.alpha(Theme.surface, topBar.barBgOpacity)
        Behavior on color { ColorAnimation { duration: Motion.medium } }
    }

    Rectangle {
        visible: topBar.barBgStyle === "floating"
        anchors.fill: parent
        anchors.topMargin: topBar.isBottomBar ? 2 : 6
        anchors.bottomMargin: topBar.isBottomBar ? 6 : 2
        anchors.leftMargin: Math.max(4, topBar.barEdgeMargin)
        anchors.rightMargin: Math.max(4, topBar.barEdgeMargin)
        radius: topBar.barPillRadius
        color: Theme.alpha(Theme.surfaceContainerLow, topBar.barBgOpacity)
        border.width: topBar.barPillBorderWidth
        border.color: Theme.glassBorder
        Behavior on color { ColorAnimation { duration: Motion.medium } }
    }

    readonly property var builtInItemIds: ["clock", "pss", "workspaces", "media", "tray", "keyboard", "notifications", "status"]
    readonly property var allItemIds: {
        const out = builtInItemIds.slice();
        const seen = {};
        for (let i = 0; i < out.length; i++) seen[out[i]] = true;
        const sections = [topBarLeft, topBarCenter, topBarRight];
        for (let s = 0; s < sections.length; s++) {
            const arr = arrayToJs(sections[s]);
            for (let i = 0; i < arr.length; i++) {
                const id = arr[i];
                if (id.startsWith("plugin:") && !seen[id]) {
                    seen[id] = true;
                    out.push(id);
                }
            }
        }
        return out;
    }
    readonly property var topBarLeft: (Core.config && Core.config.topBarLeft !== undefined && Core.config.topBarLeft !== null) ? Core.config.topBarLeft : ["clock"]
    readonly property var topBarCenter: (Core.config && Core.config.topBarCenter !== undefined && Core.config.topBarCenter !== null) ? Core.config.topBarCenter : ["workspaces"]
    readonly property var topBarRight: (Core.config && Core.config.topBarRight !== undefined && Core.config.topBarRight !== null) ? Core.config.topBarRight : ["media", "tray", "keyboard", "notifications", "status"]
    readonly property int sectionSpacing: cfg.barSectionSpacing !== undefined ? Number(cfg.barSectionSpacing) : 8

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
    onSectionSpacingChanged: recomputeLayout(true)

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
            radius: topBar.barPillRadius
            color: calOpen
                ? Theme.primary
                : (clockMouse.containsMouse
                    ? Theme.alpha(Theme.surfaceContainerHigh, 0.75)
                    : topBar.pillBgColor("clock", "transparent", "none"))
            border.width: calOpen ? 0 : topBar.pillBorderWidth("clock", "none")
            border.color: topBar.pillBorderColor("clock", Theme.glassBorder, "none")
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            RowLayout {
                id: clockRow
                anchors.centerIn: parent
                spacing: 8

                TextMetrics {
                    id: digitMetrics0
                    font: clockTimePrefix.font
                    text: "0"
                }

                TextMetrics {
                    id: digitMetrics4
                    font: clockTimePrefix.font
                    text: "4"
                }

                readonly property real secDigitW: Math.ceil(Math.max(digitMetrics0.advanceWidth, digitMetrics4.advanceWidth))

                Row {
                    visible: !topBar.clockCustomHasTime
                    spacing: 0

                    Text {
                        id: clockTimePrefix
                        text: topBar.timePrefix
                        color: clockPill.calOpen ? Theme.fgPrimary : topBar.pillFgColor("clock", Theme.fgSurface, "none")
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        font.features: ({ "tnum": 1 })
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                    }

                    Text {
                        visible: topBar.clockShowSeconds && topBar.timeSec.length === 2
                        width: clockRow.secDigitW
                        horizontalAlignment: Text.AlignHCenter
                        text: topBar.timeSec.charAt(0)
                        color: clockTimePrefix.color
                        font: clockTimePrefix.font
                    }

                    Text {
                        visible: topBar.clockShowSeconds && topBar.timeSec.length === 2
                        width: clockRow.secDigitW
                        horizontalAlignment: Text.AlignHCenter
                        text: topBar.timeSec.charAt(1)
                        color: clockTimePrefix.color
                        font: clockTimePrefix.font
                    }

                    Text {
                        visible: topBar.timeSuffix.length > 0
                        text: topBar.timeSuffix
                        color: clockTimePrefix.color
                        font: clockTimePrefix.font
                    }
                }
                Text {
                    id: clockDateText
                    visible: topBar.clockShowDate || topBar.clockCustomHasTime
                    text: topBar.dateText
                    color: clockPill.calOpen
                        ? Theme.alpha(Theme.fgPrimary, topBar.clockCustomHasTime ? 1.0 : 0.85)
                        : topBar.pillFgColor("clock", topBar.clockCustomHasTime ? Theme.fgSurface : Theme.fgSurfaceVariant, "none")
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: topBar.clockCustomHasTime ? Font.DemiBold : Font.Medium
                    font.features: ({ "tnum": 1 })
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }
            }

            MouseArea {
                id: clockMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onEntered: Core.playSound("hover", 0)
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
        TopBarCenterPill {
            barWin: topBar
        }
    }

    Component {
        id: mediaComp
        TopBarMediaPill {
            barWin: topBar
        }
    }

    Component {
        id: trayComp
        TopBarTrayPill {
            topBarRef: topBar
        }
    }

    Component {
        id: keyboardComp
        Rectangle {
            id: kbPill
            readonly property var umb: Core.umbriel || ({})
            readonly property bool supported: umb.supportsKeyboardLayoutSwitch !== false
            readonly property bool shown: supported && (Boolean(umb.hasMultipleLayouts) || (Boolean(topBar.cfg.kbAlwaysShow) && String(umb.currentLayoutCode || "").length > 0))
            readonly property bool barShown: opacity > 0.01 || Layout.preferredWidth > 1
            readonly property bool kbOpen: topBar.activeOverlay === "keyboard"
            visible: barShown
            opacity: shown ? 1.0 : 0.0
            scale: shown ? 1.0 : 0.75
            clip: true

            Layout.preferredWidth: shown ? Math.max(24, kbCodeTxt.implicitWidth + 10) : 0
            Layout.preferredHeight: 24
            radius: Math.min(12, topBar.barPillRadius)
            color: kbOpen
                ? Theme.primary
                : (kbBarMouse.containsMouse
                    ? Theme.alpha(Theme.surfaceContainerHigh, 0.75)
                    : topBar.pillBgColor("keyboard", "transparent", "none"))
            border.width: kbOpen ? 0 : topBar.pillBorderWidth("keyboard", "none")
            border.color: topBar.pillBorderColor("keyboard", Theme.glassBorder, "none")

            Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
            Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping; epsilon: 0.01 } }
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            Text {
                id: kbCodeTxt
                anchors.centerIn: parent
                text: String(kbPill.umb.currentLayoutCode || "")
                color: kbPill.kbOpen ? Theme.fgPrimary : topBar.pillFgColor("keyboard", Theme.fgSurface, "none")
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
                onEntered: Core.playSound("hover", 0)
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
            readonly property bool hideWhenEmpty: Boolean(topBar.cfg.notifHideWhenEmpty)
            readonly property bool showBadge: topBar.cfg.notifShowBadge !== undefined ? Boolean(topBar.cfg.notifShowBadge) : true
            readonly property bool barShown: (topBar.cfg.featureNotifications !== false) && (!hideWhenEmpty || unreadCount > 0 || dnd || notifOpen)
            visible: barShown

            Layout.preferredWidth: barShown ? 24 : 0
            Layout.preferredHeight: 24
            radius: Math.min(12, topBar.barPillRadius)
            color: notifOpen
                ? Theme.primary
                : (bellMouse.containsMouse
                    ? Theme.alpha(Theme.surfaceContainerHigh, 0.75)
                    : topBar.pillBgColor("notifications", "transparent", "none"))
            border.width: notifOpen ? 0 : topBar.pillBorderWidth("notifications", "none")
            border.color: topBar.pillBorderColor("notifications", Theme.glassBorder, "none")
            Behavior on color { ColorAnimation { duration: Motion.fast } }

            VectorIcon {
                x: Math.round((parent.width - width) / 2)
                y: Math.round((parent.height - height) / 2)
                name: "bell"
                iconSize: 16
                color: bellPill.notifOpen ? Theme.fgPrimary : topBar.pillFgColor("notifications", Theme.fgSurface, "none")
                accentColor: bellPill.notifOpen ? Theme.fgPrimary : Theme.primary
                stateDnd: bellPill.dnd
                stateUnread: bellPill.showBadge && bellPill.unreadCount > 0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on accentColor { ColorAnimation { duration: Motion.fast } }
            }

            MouseArea {
                id: bellMouse
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onEntered: Core.playSound("hover", 0)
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
        anchors.leftMargin: topBar.barBgStyle === "floating" ? topBar.barEdgeMargin + 10 : topBar.barEdgeMargin
        anchors.rightMargin: topBar.barBgStyle === "floating" ? topBar.barEdgeMargin + 10 : topBar.barEdgeMargin
        anchors.topMargin: topBar.barBgStyle === "floating" ? (topBar.isBottomBar ? 2 : 6) : 0
        anchors.bottomMargin: topBar.barBgStyle === "floating" ? (topBar.isBottomBar ? 6 : 2) : 0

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
                readonly property bool isPluginItem: String(modelData).startsWith("plugin:")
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
                    sourceComponent: slot.isPluginItem ? inlinePluginBarComp : topBar.componentForItem(slot.modelData)
                    onLoaded: Qt.callLater(function() { topBar.recomputeLayout(false); })
                }

                Component {
                    id: inlinePluginBarComp
                    PluginBarSlot {
                        slotRef: slot.modelData
                        topBarRef: topBar
                    }
                }
            }
        }
    }
}
