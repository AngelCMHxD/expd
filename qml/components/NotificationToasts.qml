import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"

// Exact v1 Expressive Shell Stacked Notification Toasts (lazy-loaded by Shell.qml)
// - Up to 2 full cards + peeking deck on 3+
// - Hover expands stack & pauses 5s Canvas countdown ring around ×
// - Click invokes default action / focuses app; right-click or × dismisses
// - Click-through outside stack via LayerWindow.maskRect
// - Emits emptyDone() once all toasts finish animating out so Shell unloads the Loader!
LayerWindow {
    id: toastWin

    property bool suppressed: false
    signal emptyDone()

    readonly property int cardWidth: 356
    readonly property int padRight: 14
    readonly property int padTop: 6
    readonly property int overshootPad: 28

    property bool stackExpanded: false
    property int layoutRev: 0

    layerVisible: !suppressed && toastModel.count > 0
    anchorTop: true
    anchorRight: true
    marginTop: Core.sideBySide ? 42 : 36
    width: padRight + cardWidth + overshootPad
    height: Math.max(80, Math.round(padTop + toastStack.fullExpandedHeight + overshootPad))
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: "none"
    scope: "expressive-toasts"
    maskEnabled: true
    maskRect: Qt.rect(
        toastStack.x,
        toastStack.y,
        toastStack.width,
        Math.max(1, Math.round(toastStack.stackHeight))
    )

    function toFileUrl(path) {
        if (!path || path.length === 0) return "";
        let p = String(path);
        if (p.indexOf("file://") === 0) p = p.slice(7);
        if (p.indexOf("/") === 0) {
            return "image://expressive/file/" + encodeURIComponent(p);
        }
        return "image://expressive/icon/" + encodeURIComponent(p);
    }

    function resolveAppIcon(n) {
        if (n.desktopEntry && n.desktopEntry.length > 0) {
            return "image://expressive/app/" + encodeURIComponent(n.desktopEntry);
        }
        if (n.appIcon && n.appIcon.length > 0) {
            return toFileUrl(n.appIcon);
        }
        if (n.appName && n.appName.length > 0) {
            return "image://expressive/app/" + encodeURIComponent(n.appName);
        }
        return "";
    }

    function pushEntry(entry) {
        if (!entry) return;
        const appIconSrc = resolveAppIcon(entry);
        let ctxImg = "";
        if (entry.hasImageData) ctxImg = "image://expressive/notif/" + entry.id;
        else if (entry.imagePath && entry.imagePath.length > 0) ctxImg = toFileUrl(entry.imagePath);
        const isCtx = ctxImg.length > 0;

        // Replace existing toast with same id if updated
        for (let i = 0; i < toastModel.count; i++) {
            if (toastModel.get(i).uid === entry.id) {
                toastModel.remove(i);
                break;
            }
        }
        // Cap visible deck at 6 toasts so notification storms stay bounded
        while (toastModel.count >= 6) {
            toastModel.remove(toastModel.count - 1);
        }

        toastModel.insert(0, {
            uid: entry.id,
            appName: entry.appName || "Notification",
            desktopEntry: entry.desktopEntry || "",
            iconSource: isCtx ? ctxImg : appIconSrc,
            appBadgeSource: appIconSrc,
            isContextImage: isCtx,
            summary: entry.summary || "",
            body: entry.body || "",
            time: entry.timeLabel || "",
            hasDefaultAction: Boolean(entry.hasDefaultAction),
            closing: false
        });
    }

    function markClosing(uid) {
        for (let i = 0; i < toastModel.count; i++) {
            if (toastModel.get(i).uid === uid) {
                toastModel.setProperty(i, "closing", true);
                break;
            }
        }
    }

    function removeFromModel(uid) {
        for (let i = 0; i < toastModel.count; i++) {
            if (toastModel.get(i).uid === uid) {
                toastModel.remove(i);
                break;
            }
        }
        if (toastModel.count === 0) {
            emptyDone();
        }
    }

    function openToast(uid, desktopEntry, appName, hasDefaultAction) {
        if (hasDefaultAction) {
            Core.dispatch("notifications.invokeAction", { id: uid, actionId: "default" });
        }
        const wins = (Core.umbriel && Core.umbriel.windows) ? Core.umbriel.windows : [];
        const targetEntry = (desktopEntry || "").toLowerCase();
        const targetApp = (appName || "").toLowerCase();
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            const aid = (w.appId || "").toLowerCase();
            if ((targetEntry && aid === targetEntry) || (targetApp && aid.indexOf(targetApp) !== -1)) {
                Core.dispatch("umbriel.focusWindow", { id: w.id });
                break;
            }
        }
        markClosing(uid);
    }

    ListModel {
        id: toastModel
        onCountChanged: {
            toastWin.layoutRev++;
            if (count <= 2) toastWin.stackExpanded = false;
        }
    }

    Timer {
        id: collapseDelay
        interval: 260
        onTriggered: {
            if (!stackHover.hovered) toastWin.stackExpanded = false;
        }
    }

    Item {
        id: toastStack
        x: toastWin.overshootPad
        y: toastWin.padTop
        width: toastWin.cardWidth
        height: stackHeight

        readonly property int gap: 8

        function cardH(idx) {
            const it = toastRepeater.itemAt(idx);
            return it ? it.cardHeight : 68;
        }

        function expandedY(idx) {
            let yPos = 0;
            for (let i = 0; i < idx; i++) {
                yPos += cardH(i) + gap;
            }
            return yPos;
        }

        function collapsedBottomOfSecond() {
            if (toastModel.count <= 0) return 0;
            if (toastModel.count === 1) return cardH(0);
            return cardH(0) + gap + cardH(1);
        }

        readonly property real fullExpandedHeight: {
            const _rev = toastWin.layoutRev;
            const n = toastModel.count;
            if (n === 0) return 0;
            let total = 0;
            for (let i = 0; i < n; i++) {
                total += cardH(i) + (i < n - 1 ? gap : 0);
            }
            return total;
        }

        readonly property real stackHeight: {
            const _rev = toastWin.layoutRev;
            const n = toastModel.count;
            if (n === 0) return 0;
            if (toastWin.stackExpanded || n <= 2) {
                return fullExpandedHeight;
            }
            const peekExtra = n >= 4 ? 17 : 11;
            return collapsedBottomOfSecond() + peekExtra;
        }

        HoverHandler {
            id: stackHover
            onHoveredChanged: {
                if (hovered) {
                    collapseDelay.stop();
                    if (toastModel.count > 2) toastWin.stackExpanded = true;
                } else {
                    collapseDelay.restart();
                }
            }
        }

        Repeater {
            id: toastRepeater
            model: toastModel

            delegate: Rectangle {
                id: toastCard
                required property int uid
                required property string appName
                required property string desktopEntry
                required property string iconSource
                required property string appBadgeSource
                required property bool isContextImage
                required property string summary
                required property string body
                required property string time
                required property bool hasDefaultAction
                required property bool closing
                required property int index

                property bool appeared: false
                readonly property bool activeState: appeared && !closing
                readonly property bool isCollapsedOverflow: !toastWin.stackExpanded && index >= 2
                readonly property real cardHeight: Math.max(64, row.implicitHeight + 24)

                onCardHeightChanged: toastWin.layoutRev++
                Component.onCompleted: {
                    toastWin.layoutRev++;
                    appeared = true;
                }

                z: 200 - index
                width: toastStack.width
                height: cardHeight
                radius: Theme.radiusLarge
                color: Theme.glassSurfaceHigh
                border.width: 1
                border.color: Theme.glassBorder

                y: {
                    const _rev = toastWin.layoutRev;
                    if (!isCollapsedOverflow) {
                        return toastStack.expandedY(index);
                    }
                    const bottom2 = toastStack.collapsedBottomOfSecond();
                    const peekOffset = index === 2 ? 10 : 16;
                    return Math.max(0, bottom2 - cardHeight + peekOffset);
                }

                Behavior on y {
                    SpringAnimation { spring: 10.5; damping: 0.62; epsilon: 0.5 }
                }

                transformOrigin: Item.Bottom
                scale: {
                    if (!activeState) return closing ? 0.84 : 0.78;
                    if (!isCollapsedOverflow) return 1.0;
                    if (index === 2) return 0.94;
                    if (index === 3) return 0.88;
                    return 0.84;
                }
                opacity: {
                    if (!activeState) return 0.0;
                    if (!isCollapsedOverflow) return 1.0;
                    if (index === 2) return 0.86;
                    if (index === 3) return 0.45;
                    return 0.0;
                }
                visible: opacity > 0.01 || !appeared

                transform: Translate {
                    x: toastCard.closing ? 24 : 0
                    y: toastCard.appeared ? 0 : -12
                    Behavior on x { NumberAnimation { duration: 180; easing.type: Easing.InCubic } }
                    Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                }

                Behavior on scale {
                    SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping }
                }
                Behavior on opacity { NumberAnimation { duration: toastCard.closing ? 160 : 180 } }

                Timer {
                    id: removeTimer
                    interval: 190
                    running: toastCard.closing
                    onTriggered: toastWin.removeFromModel(toastCard.uid)
                }

                property real timeLeft: 1.0

                NumberAnimation on timeLeft {
                    from: 1.0
                    to: 0.0
                    duration: 5000
                    running: !toastCard.closing
                    paused: stackHover.hovered || toastWin.stackExpanded
                    onFinished: {
                        if (!toastCard.closing) toastWin.markClosing(toastCard.uid);
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    enabled: !toastCard.closing && !toastCard.isCollapsedOverflow
                    cursorShape: Qt.PointingHandCursor
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onClicked: mouse => {
                        if (mouse.button === Qt.RightButton) {
                            toastWin.markClosing(toastCard.uid);
                        } else {
                            toastWin.openToast(toastCard.uid, toastCard.desktopEntry, toastCard.appName, toastCard.hasDefaultAction);
                        }
                    }
                }

                RowLayout {
                    id: row
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 14
                    spacing: 12
                    opacity: toastCard.isCollapsedOverflow ? 0.0 : 1.0
                    Behavior on opacity { NumberAnimation { duration: 140 } }

                    Item {
                        Layout.preferredWidth: 40
                        Layout.preferredHeight: 40

                        ClippingRect {
                            anchors.centerIn: parent
                            width: 38
                            height: 38
                            radius: toastCard.isContextImage ? 19 : 12
                            color: Theme.primaryContainer

                            Image {
                                id: toastIconImg
                                anchors.fill: parent
                                anchors.margins: toastCard.isContextImage ? 0 : 5
                                visible: toastCard.iconSource.length > 0 && status === Image.Ready
                                source: toastCard.iconSource
                                fillMode: toastCard.isContextImage ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                                sourceSize.width: 76
                                sourceSize.height: 76
                                asynchronous: true
                                smooth: true
                                mipmap: true
                            }

                            Text {
                                anchors.centerIn: parent
                                visible: !toastIconImg.visible
                                text: "󰂚"
                                color: Theme.fgPrimaryContainer
                                font.family: Theme.fontMono
                                font.pixelSize: 16
                            }
                        }

                        Rectangle {
                            visible: toastCard.isContextImage && toastCard.appBadgeSource.length > 0 && toastBadgeImg.status === Image.Ready
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            width: 17
                            height: 17
                            radius: 8.5
                            color: Theme.surfaceContainerHigh
                            border.width: 1.5
                            border.color: Theme.surfaceContainer

                            Image {
                                id: toastBadgeImg
                                anchors.centerIn: parent
                                width: 11
                                height: 11
                                sourceSize.width: 22
                                sourceSize.height: 22
                                asynchronous: true
                                smooth: true
                                mipmap: true
                                source: toastCard.appBadgeSource
                            }
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        spacing: 2

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                Layout.fillWidth: true
                                text: toastCard.summary || toastCard.appName
                                elide: Text.ElideRight
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: toastCard.time
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            visible: toastCard.body.length > 0
                            text: toastCard.body
                            wrapMode: Text.WordWrap
                            maximumLineCount: 3
                            elide: Text.ElideRight
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                        }
                    }

                    Item {
                        Layout.preferredWidth: 26
                        Layout.preferredHeight: 26

                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: 2
                            radius: 11
                            color: closeM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                        }

                        Canvas {
                            id: ringCanvas
                            anchors.fill: parent
                            property real frac: toastCard.timeLeft
                            property color ringColor: Theme.primary
                            property color trackColor: Theme.alpha(Theme.fgSurfaceVariant, 0.22)

                            onFracChanged: requestPaint()
                            onRingColorChanged: requestPaint()
                            Component.onCompleted: requestPaint()

                            onPaint: {
                                const ctx = getContext("2d");
                                ctx.clearRect(0, 0, width, height);
                                const cx = width / 2;
                                const cy = height / 2;
                                const r = (Math.min(width, height) / 2) - 1.6;

                                ctx.strokeStyle = trackColor;
                                ctx.lineWidth = 1.7;
                                ctx.beginPath();
                                ctx.arc(cx, cy, r, 0, Math.PI * 2);
                                ctx.stroke();

                                if (frac > 0.005) {
                                    ctx.strokeStyle = ringColor;
                                    ctx.lineWidth = 1.7;
                                    ctx.lineCap = "round";
                                    ctx.beginPath();
                                    const start = -Math.PI / 2;
                                    ctx.arc(cx, cy, r, start, start + Math.PI * 2 * frac, false);
                                    ctx.stroke();
                                }
                            }
                        }

                        Text {
                            anchors.centerIn: parent
                            text: "󰅖"
                            color: closeM.containsMouse ? Theme.fgSurface : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                        }

                        MouseArea {
                            id: closeM
                            anchors.fill: parent
                            hoverEnabled: true
                            enabled: !toastCard.isCollapsedOverflow
                            cursorShape: Qt.PointingHandCursor
                            onClicked: toastWin.markClosing(toastCard.uid)
                        }
                    }
                }
            }
        }
    }
}
