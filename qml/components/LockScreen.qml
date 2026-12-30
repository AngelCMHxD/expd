import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import Expressive 1.0
import "../theme"

// M3 Expressive Lock Screen backed by Rust PAM + parallel fprintd-verify.
// Features the top-right status readout, pulsing fingerprint icon above the clock,
// hidden-until-typing frosted unlock card, and shape-morphing password dots.
LayerWindow {
    id: lockWin

    signal unlockedDone()

    property bool isSecondary: false
    readonly property string secondaryMode: String((Core.config && Core.config.secondaryLockDisplay) || "clock")
    readonly property bool showFullUi: !isSecondary || secondaryMode === "mirror"
    readonly property bool showClock: !isSecondary || secondaryMode === "clock" || secondaryMode === "mirror"
    readonly property bool showWallpaper: !isSecondary || secondaryMode !== "black"

    readonly property bool requirePassword: (Core.config && Core.config.lockRequirePassword !== undefined)
        ? Boolean(Core.config.lockRequirePassword)
        : true
    readonly property var st: Core.lockState || ({})
    readonly property bool isLocked: Boolean(st.locked)
    readonly property bool isRestored: Boolean(st.restored)
    readonly property bool inGrace: Boolean(st.inGrace)
    readonly property bool authenticating: Boolean(st.authenticating)
    readonly property bool waitingCooldown: Boolean(st.waitingCooldown)
    readonly property bool fprintActive: Boolean(st.fprintActive)
    readonly property string hint: String(st.hint || "")
    readonly property string errorText: String(st.error || "")
    readonly property bool serverError: Boolean(st.isError)
    readonly property int shakeTick: Number(st.shakeTick || 0)
    readonly property string user: String(st.user || "user")
    readonly property string wallPath: (Core.wallpaper && Core.wallpaper.current) ? String(Core.wallpaper.current) : ""
    readonly property bool use24h: Boolean(Core.config && Core.config.use24hClock)

    // Live status bar properties
    readonly property bool micMuted: Boolean(Core.audio && Core.audio.micMuted)
    readonly property bool hasBattery: Boolean(Core.battery && Core.battery.hasBattery)
    readonly property int batteryPercent: (Core.battery && Core.battery.percent !== undefined) ? Core.battery.percent : 100
    readonly property bool batteryCharging: Boolean(Core.battery && Core.battery.charging)
    readonly property bool hasWifi: Boolean(Core.network && Core.network.hasWifi)
    readonly property bool wifiEnabled: Boolean(Core.network && Core.network.wifiEnabled)
    readonly property bool wifiConnected: Boolean(Core.network && Core.network.wifiConnected)
    readonly property int wifiStrength: (Core.network && Core.network.wifiStrength !== undefined) ? Core.network.wifiStrength : 0

    property bool localErrorCleared: false
    property bool submitting: false
    property bool pendingSubmit: false
    property bool showBusyUi: false
    property int submittedDotCount: 0
    readonly property bool isAuthBusy: authenticating || submitting
    readonly property bool isBusyVisual: isAuthBusy && showBusyUi
    readonly property bool isError: serverError && !localErrorCleared && !isAuthBusy
    readonly property string statusMessage: isBusyVisual
        ? (waitingCooldown ? "Please wait..." : "Unlocking...")
        : (isError ? errorText : "")
    property bool activeView: false
    property bool revealStarted: false
    property bool unlocking: false
    property bool blurredOnUnlock: false
    property string clockTime: ""
    property string clockDate: ""

    function startReveal() {
        if (revealStarted || unlocking || !isLocked) return;
        revealStarted = true;
        revealFallbackTimer.stop();
        lockAnim.restart();
        activeView = true;
    }

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: isSecondary ? "none" : "exclusive"
    scope: "expressive-lock"

    function updateClock() {
        const d = new Date();
        clockTime = d.toLocaleTimeString(Qt.locale("en_US"), use24h ? "HH:mm" : "h:mm");
        clockDate = d.toLocaleDateString(Qt.locale("en_US"), "dddd, MMMM d");
    }

    function focusPrimaryTarget() {
        if (isSecondary) return;
        if (requirePassword) {
            pwInput.forceActiveFocus();
        } else {
            curtainKeySink.forceActiveFocus();
        }
    }

    function unlockDirect() {
        if (requirePassword || !isLocked || unlocking) return;
        Core.dispatch("lock.unlockDirect", {});
    }

    function submitPassword() {
        if (!requirePassword) {
            unlockDirect();
            return;
        }
        if (pwInput.text.length === 0) return;
        if (isAuthBusy) {
            pendingSubmit = true;
            return;
        }
        const pw = pwInput.text;
        submittedDotCount = pw.length;
        localErrorCleared = false;
        pendingSubmit = false;
        submitting = true;
        showBusyUi = false;
        busyUiTimer.restart();
        pwInput.text = "";
        Core.dispatch("lock.submit", { password: pw });
    }

    onAuthenticatingChanged: {
        if (!authenticating) {
            submitting = false;
            showBusyUi = false;
            busyUiTimer.stop();
            if (pendingSubmit && isLocked && pwInput.text.length > 0) {
                pendingSubmit = false;
                Qt.callLater(lockWin.submitPassword);
            }
        }
    }

    onShakeTickChanged: {
        if (shakeTick > 0) {
            submitting = false;
            showBusyUi = false;
            busyUiTimer.stop();
            submittedDotCount = 0;
            shakeAnim.restart();
            if (pwInput.text.length === 0) {
                localErrorCleared = false;
                dotsArea.syncDots(0);
            } else {
                localErrorCleared = true;
                if (pendingSubmit) {
                    pendingSubmit = false;
                    Qt.callLater(lockWin.submitPassword);
                }
            }
            if (!isSecondary) {
                lockWin.focusPrimaryTarget();
            }
        }
    }

    onRequirePasswordChanged: {
        if (!isSecondary && isLocked && !unlocking) {
            focusTimer.restart();
        }
    }

    onIsLockedChanged: {
        if (!isLocked && !unlocking) {
            submitting = false;
            pendingSubmit = false;
            showBusyUi = false;
            submittedDotCount = 0;
            busyUiTimer.stop();
            pwInput.text = "";
            dotsArea.syncDots(0);
            powerRow.pendingAction = "";
            powerRow.confirmFocused = false;
            powerRow.focusedIndex = -1;
            unlocking = true;
            activeView = false;
            revealFallbackTimer.stop();
            lockAnim.stop();
            unlockAnim.from = root.opacity;
            unlockAnim.restart();
        } else if (isLocked && (unlocking || unlockAnim.running)) {
            // Re-locked during the 240ms fade-out: abort unlock immediately so the lock screen stays armed.
            unlockAnim.stop();
            unlocking = false;
            revealStarted = true;
            root.opacity = 1.0;
            activeView = true;
            if (!isSecondary) focusTimer.restart();
        }
    }

    Component.onCompleted: {
        updateClock();
        if (!isSecondary) focusTimer.restart();
        if (isRestored) {
            revealStarted = true;
            root.opacity = 1.0;
            activeView = true;
            return;
        }
        root.opacity = 0.0;
        activeView = false;
        if (!showWallpaper || wallPath.length === 0 || lockBgImg.status === Image.Ready || lockBgImg.status === Image.Error) {
            startReveal();
        } else {
            revealFallbackTimer.restart();
        }
    }

    Timer {
        id: revealFallbackTimer
        interval: 2000
        onTriggered: lockWin.startReveal()
    }

    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: lockWin.updateClock()
    }

    Timer {
        id: focusTimer
        interval: 50
        onTriggered: lockWin.focusPrimaryTarget()
    }

    Timer {
        id: busyUiTimer
        interval: 150
        onTriggered: {
            if (lockWin.isAuthBusy) {
                lockWin.showBusyUi = true;
            }
        }
    }

    NumberAnimation {
        id: lockAnim
        target: root
        property: "opacity"
        from: 0.0
        to: 1.0
        duration: 240
        easing.type: Easing.OutCubic
    }

    NumberAnimation {
        id: unlockAnim
        target: root
        property: "opacity"
        from: 1.0
        to: 0.0
        duration: 240
        easing.type: Easing.OutCubic
        onFinished: {
            if (lockWin.unlocking) {
                lockWin.unlockedDone();
            }
        }
    }

    Item {
        id: root
        anchors.fill: parent
        opacity: 0.0

        // Keyboard sink for passwordless curtain mode (Return, Enter, Space unlock immediately;
        // intentionally no catch-all Keys.onPressed so media/volume keys never unlock accidentally).
        Item {
            id: curtainKeySink
            anchors.fill: parent
            enabled: !lockWin.isSecondary && !lockWin.requirePassword && lockWin.isLocked && !lockWin.unlocking
            focus: !lockWin.isSecondary && !lockWin.requirePassword

            Keys.onReturnPressed: event => {
                event.accepted = true;
                lockWin.unlockDirect();
            }
            Keys.onEnterPressed: event => {
                event.accepted = true;
                lockWin.unlockDirect();
            }
            Keys.onSpacePressed: event => {
                event.accepted = true;
                lockWin.unlockDirect();
            }
            Keys.onTabPressed: event => {
                event.accepted = true;
                powerRow.handleTab();
            }
            Keys.onBacktabPressed: event => {
                event.accepted = true;
                powerRow.handleBacktab();
            }
            Keys.onEscapePressed: event => {
                if (powerRow.pendingAction !== "") {
                    event.accepted = true;
                    powerRow.pendingAction = "";
                    powerRow.confirmFocused = false;
                }
            }
        }

        // Click-anywhere catcher for passwordless curtain mode (sits below status bar, media card, hint pill, and power buttons)
        MouseArea {
            id: curtainClickArea
            anchors.fill: parent
            z: 1
            visible: !lockWin.requirePassword && lockWin.isLocked && !lockWin.unlocking
            acceptedButtons: Qt.LeftButton
            onClicked: {
                if (powerRow.pendingAction !== "") {
                    powerRow.pendingAction = "";
                    powerRow.confirmFocused = false;
                    return;
                }
                lockWin.unlockDirect();
            }
        }

        // Grace-period input catcher: any real mouse movement, click, or scroll
        // cancels auto-lock during the grace window, then disappears completely.
        MouseArea {
            id: graceCatcher
            anchors.fill: parent
            z: 999
            visible: lockWin.inGrace && lockWin.isLocked && !lockWin.unlocking
            hoverEnabled: true
            acceptedButtons: Qt.AllButtons
            property real initX: -1
            property real initY: -1
            onVisibleChanged: {
                initX = -1;
                initY = -1;
            }
            onPositionChanged: mouse => {
                if (initX < 0) {
                    initX = mouse.x;
                    initY = mouse.y;
                    return;
                }
                const dx = mouse.x - initX;
                const dy = mouse.y - initY;
                if (dx * dx + dy * dy >= 16) {
                    Core.dispatch("lock.graceActivity", {});
                }
            }
            onPressed: Core.dispatch("lock.graceActivity", {})
            onWheel: Core.dispatch("lock.graceActivity", {})
        }

        // Solid black backdrop for secondary "black" mode
        Rectangle {
            anchors.fill: parent
            visible: !lockWin.showWallpaper
            color: "#000000"
        }

        // Wallpaper backdrop
        Rectangle {
            anchors.fill: parent
            visible: lockWin.showWallpaper && lockBgImg.status !== Image.Ready
            color: Theme.surface
        }

        Image {
            id: lockBgImg
            anchors.fill: parent
            visible: lockWin.showWallpaper && lockWin.wallPath.length > 0
            source: (lockWin.showWallpaper && lockWin.wallPath.length > 0 && lockWin.width > 0 && lockWin.height > 0)
                ? (/\.(mp4|m4v|webm|mov|mkv)$/i.test(lockWin.wallPath)
                    ? ("image://expressive/file/" + encodeURIComponent(lockWin.wallPath))
                    : ("file://" + lockWin.wallPath))
                : ""
            sourceSize: Qt.size(Math.max(1, lockWin.width), Math.max(1, lockWin.height))
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: true
            smooth: true
            onStatusChanged: {
                if (status === Image.Ready || status === Image.Error) {
                    lockWin.startReveal();
                }
            }
        }

        // Smooth wallpaper blur when the unlock card appears (typing / authenticating / error)
        MultiEffect {
            anchors.fill: lockBgImg
            source: lockBgImg
            blurEnabled: true
            blurMax: 60
            blur: (lockWin.unlocking ? lockWin.blurredOnUnlock : authCard.authVisible) ? 0.85 : 0.0
            visible: lockBgImg.visible && blur > 0.01
            Behavior on blur { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
        }

        // Atmospheric scrim
        Rectangle {
            anchors.fill: parent
            visible: lockWin.showWallpaper
            color: Qt.rgba(0, 0, 0, 0.44)
        }

        // Top-right live status readout
        RowLayout {
            visible: lockWin.showFullUi
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.topMargin: 22
            anchors.rightMargin: 26
            spacing: 12
            z: 5

            VectorIcon {
                visible: lockWin.micMuted
                name: "mic"
                iconSize: 16
                color: Theme.error
                stateMuted: true
            }

            VectorIcon {
                name: lockWin.hasWifi ? "wifi" : "ethernet"
                iconSize: 16
                color: Theme.fgSurface
                stateEnabled: lockWin.wifiEnabled
                stateConnected: lockWin.wifiConnected
                stateStrength: lockWin.wifiStrength
            }

            RowLayout {
                visible: lockWin.hasBattery
                Layout.alignment: Qt.AlignVCenter
                spacing: 6

                Canvas {
                    id: lockBatCanvas
                    Layout.preferredWidth: 28
                    Layout.preferredHeight: 16
                    Layout.alignment: Qt.AlignVCenter
                    antialiasing: true
                    property color fgCol: Theme.fgSurface
                    property color accCol: Theme.primary
                    property int pct: lockWin.batteryPercent
                    property bool charging: lockWin.batteryCharging
                    property real fillFrac: Math.max(0, Math.min(1, pct / 100.0))
                    property real boltT: charging ? 1.0 : 0.0

                    Behavior on fillFrac { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
                    Behavior on boltT { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                    onFgColChanged: requestPaint()
                    onAccColChanged: requestPaint()
                    onPctChanged: requestPaint()
                    onChargingChanged: requestPaint()
                    onFillFracChanged: requestPaint()
                    onBoltTChanged: requestPaint()

                    function roundedRect(ctx, x, y, w, h, r) {
                        const rr = Math.min(r, w * 0.5, h * 0.5);
                        ctx.beginPath();
                        ctx.moveTo(x + rr, y);
                        ctx.lineTo(x + w - rr, y);
                        ctx.quadraticCurveTo(x + w, y, x + w, y + rr);
                        ctx.lineTo(x + w, y + h - rr);
                        ctx.quadraticCurveTo(x + w, y + h, x + w - rr, y + h);
                        ctx.lineTo(x + rr, y + h);
                        ctx.quadraticCurveTo(x, y + h, x, y + h - rr);
                        ctx.lineTo(x, y + rr);
                        ctx.quadraticCurveTo(x, y, x + rr, y);
                        ctx.closePath();
                    }

                    function boltPath(ctx) {
                        ctx.beginPath();
                        ctx.moveTo(0.8, -5.0);
                        ctx.lineTo(-3.2, 0.5);
                        ctx.lineTo(-0.3, 0.5);
                        ctx.lineTo(-1.0, 5.0);
                        ctx.lineTo(3.2, -0.7);
                        ctx.lineTo(0.3, -0.7);
                        ctx.closePath();
                    }

                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.clearRect(0, 0, width, height);

                        const cy = height * 0.5;
                        const bodyW = 23.0;
                        const bodyH = 12.0;
                        const bx = 0.7;
                        const by = cy - bodyH * 0.5;

                        ctx.strokeStyle = Qt.rgba(fgCol.r, fgCol.g, fgCol.b, 0.86);
                        ctx.lineWidth = 1.32;
                        roundedRect(ctx, bx, by, bodyW, bodyH, 3.5);
                        ctx.stroke();

                        ctx.fillStyle = Qt.rgba(fgCol.r, fgCol.g, fgCol.b, 0.86);
                        roundedRect(ctx, bx + bodyW + 1.2, cy - 2.5, 2.0, 5.0, 1.0);
                        ctx.fill();

                        const fillW = Math.max(1.8, (bodyW - 4.2) * fillFrac);
                        let fc = accCol;
                        let fa = 0.92;
                        if (charging) {
                            fc = Qt.rgba(0.30, 0.85, 0.40, 1.0);
                            fa = 0.95;
                        } else if (pct <= 20) {
                            fc = Qt.rgba(1.0, 0.45, 0.42, 1.0);
                            fa = 0.95;
                        }
                        ctx.fillStyle = Qt.rgba(fc.r, fc.g, fc.b, fa);
                        roundedRect(ctx, bx + 2.1, by + 2.1, fillW, bodyH - 4.2, 2.0);
                        ctx.fill();

                        if (boltT > 0.02) {
                            ctx.save();
                            ctx.translate(bx + bodyW * 0.5, cy);
                            const sc = 0.4 + 0.6 * boltT;
                            ctx.scale(sc, sc);
                            ctx.lineJoin = "round";
                            ctx.lineCap = "round";

                            ctx.globalCompositeOperation = "destination-out";
                            ctx.strokeStyle = "rgba(0,0,0,1)";
                            ctx.lineWidth = 2.6;
                            boltPath(ctx);
                            ctx.stroke();
                            ctx.fill();

                            ctx.globalCompositeOperation = "source-over";
                            ctx.fillStyle = Qt.rgba(fgCol.r, fgCol.g, fgCol.b, Math.min(1.0, boltT));
                            boltPath(ctx);
                            ctx.fill();
                            ctx.restore();
                        }
                    }
                }

                Text {
                    Layout.alignment: Qt.AlignVCenter
                    verticalAlignment: Text.AlignVCenter
                    text: lockWin.batteryPercent + "%"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                }
            }
        }

        // Spring-entered main layout (independently anchored for zero layout shifts)
        Item {
            anchors.fill: parent
            scale: lockWin.activeView ? 1.0 : 0.88
            transform: Translate {
                y: lockWin.activeView ? 0 : 18
                Behavior on y { SpringAnimation { spring: 7.5; damping: 0.38; epsilon: 0.05 } }
            }
            Behavior on scale { SpringAnimation { spring: 7.5; damping: 0.38; epsilon: 0.004 } }

            // Top: Pulsing fingerprint icon + Giant M3E Clock & Date
            ColumnLayout {
                visible: lockWin.showClock
                anchors.horizontalCenter: parent.horizontalCenter
                y: Math.round(parent.height * 0.14)
                spacing: 2

                Item {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.preferredHeight: 36
                    Layout.preferredWidth: Math.max(36, fpTopRow.implicitWidth)

                    Row {
                        id: fpTopRow
                        anchors.centerIn: parent
                        spacing: 8
                        readonly property bool fpShown: lockWin.showFullUi && lockWin.requirePassword && (lockWin.fprintActive || lockWin.hint.length > 0)
                        visible: lockWin.showFullUi && lockWin.requirePassword && opacity > 0.01
                        opacity: fpShown ? 1.0 : 0.0
                        Behavior on opacity { NumberAnimation { duration: Motion.fast } }

                        Text {
                            id: fpTopIcon
                            text: "󰈷"
                            color: lockWin.hint.length > 0 ? Theme.error : Theme.primary
                            font.family: Theme.fontMono
                            font.pixelSize: 28
                            anchors.verticalCenter: parent.verticalCenter

                            SequentialAnimation on opacity {
                                running: lockWin.fprintActive && lockWin.hint.length === 0
                                loops: Animation.Infinite
                                NumberAnimation { from: 1.0; to: 0.45; duration: 1100; easing.type: Easing.InOutSine }
                                NumberAnimation { from: 0.45; to: 1.0; duration: 1100; easing.type: Easing.InOutSine }
                                onStopped: fpTopIcon.opacity = 1.0
                            }
                        }

                        Text {
                            visible: lockWin.hint.length > 0
                            text: lockWin.hint
                            color: Theme.error
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.Medium
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: lockWin.showFullUi && lockWin.requirePassword
                        cursorShape: (lockWin.showFullUi && lockWin.requirePassword) ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: Core.dispatch("lock.retryFprint", {})
                    }
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: lockWin.clockTime
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 84
                    font.weight: Font.Bold
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: lockWin.clockDate
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 16
                    font.weight: Font.Medium
                }
            }

            // Middle: Frosted M3E Unlock Card (hidden until typing, authenticating, or error)
            Rectangle {
                id: authCard
                visible: lockWin.showFullUi && lockWin.requirePassword
                readonly property bool authVisible: lockWin.requirePassword && (pwInput.text.length > 0
                    || lockWin.submittedDotCount > 0
                    || lockWin.isAuthBusy
                    || lockWin.statusMessage.length > 0
                    || lockWin.isError)
                onAuthVisibleChanged: {
                    if (!lockWin.unlocking && lockWin.isLocked) {
                        lockWin.blurredOnUnlock = authVisible;
                    }
                }

                anchors.centerIn: parent
                width: 340
                height: authCol.implicitHeight + 36
                radius: 28
                color: Theme.alpha(Theme.surfaceContainer, 0.84)
                border.width: 1
                border.color: lockWin.isError ? Theme.error : Theme.glassBorder
                clip: true

                transformOrigin: Item.Center
                transform: Translate { id: shakeTx; x: 0 }
                opacity: authVisible ? 1.0 : 0.0
                scale: authVisible ? 1.0 : 0.86

                SequentialAnimation {
                    id: shakeAnim
                    NumberAnimation { target: shakeTx; property: "x"; to: -12; duration: 42; easing.type: Easing.OutQuad }
                    NumberAnimation { target: shakeTx; property: "x"; to: 11; duration: 52; easing.type: Easing.InOutQuad }
                    NumberAnimation { target: shakeTx; property: "x"; to: -8; duration: 52; easing.type: Easing.InOutQuad }
                    NumberAnimation { target: shakeTx; property: "x"; to: 5; duration: 48; easing.type: Easing.InOutQuad }
                    NumberAnimation { target: shakeTx; property: "x"; to: 0; duration: 42; easing.type: Easing.OutQuad }
                }

                Behavior on opacity { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on height { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                ColumnLayout {
                    id: authCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 18
                    spacing: 14

                    // User badge row
                    RowLayout {
                        Layout.alignment: Qt.AlignHCenter
                        spacing: 10

                        Rectangle {
                            Layout.preferredWidth: 34
                            Layout.preferredHeight: 34
                            radius: 17
                            color: Theme.primaryContainer

                            Text {
                                anchors.centerIn: parent
                                text: Theme.initialForName(lockWin.user)
                                color: Theme.fgPrimaryContainer
                                font.family: Theme.fontSans
                                font.pixelSize: 15
                                font.weight: Font.Bold
                            }
                        }

                        Text {
                            text: lockWin.user
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 14
                            font.weight: Font.DemiBold
                        }
                    }

                    // Pill password input (tints softly on error, M3E shape-morphing dots)
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 46
                        radius: 23
                        color: lockWin.isError
                            ? Theme.alpha(Theme.error, 0.16)
                            : Theme.surfaceContainerHigh
                        border.width: (pwInput.activeFocus || lockWin.isError) ? 1.5 : 1
                        border.color: lockWin.isError
                            ? Theme.error
                            : (pwInput.activeFocus ? Theme.primary : Theme.glassBorder)
                        Behavior on color { ColorAnimation { duration: Motion.medium } }
                        Behavior on border.color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 6
                            anchors.rightMargin: 6
                            spacing: 8

                            // Left spacer so dots & placeholder sit dead-center
                            Item {
                                Layout.preferredWidth: 34
                                Layout.preferredHeight: 34
                            }

                            Item {
                                id: dotsArea
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true

                                property int shapeCounter: 0
                                ListModel { id: pwDotsModel }

                                function syncDots(len) {
                                    if (len < pwDotsModel.count) {
                                        while (pwDotsModel.count > len) {
                                            pwDotsModel.remove(pwDotsModel.count - 1);
                                        }
                                        return;
                                    }
                                    for (let i = 0; i < pwDotsModel.count; i++) {
                                        if (!pwDotsModel.get(i).morphed) {
                                            pwDotsModel.setProperty(i, "morphed", true);
                                        }
                                    }
                                    while (pwDotsModel.count < len) {
                                        pwDotsModel.append({
                                            shapeKind: (shapeCounter++) % 5,
                                            morphed: false
                                        });
                                    }
                                }

                                TextInput {
                                    id: pwInput
                                    anchors.fill: parent
                                    echoMode: TextInput.Password
                                    opacity: 0
                                    enabled: !lockWin.isSecondary

                                    onTextChanged: {
                                        if (text.length > 0) {
                                            if (lockWin.submittedDotCount > 0) {
                                                lockWin.submittedDotCount = 0;
                                                dotsArea.syncDots(0);
                                            }
                                            dotsArea.syncDots(text.length);
                                            if (lockWin.isError) {
                                                lockWin.localErrorCleared = true;
                                            }
                                        } else if (lockWin.submittedDotCount === 0) {
                                            lockWin.pendingSubmit = false;
                                            dotsArea.syncDots(0);
                                        }
                                    }

                                    Keys.onPressed: event => {
                                        if (lockWin.inGrace) {
                                            event.accepted = true;
                                            Core.dispatch("lock.graceActivity", {});
                                        }
                                    }
                                    Keys.onReturnPressed: lockWin.submitPassword()
                                    Keys.onEnterPressed: lockWin.submitPassword()
                                    Keys.onTabPressed: event => {
                                        event.accepted = true;
                                        powerRow.handleTab();
                                    }
                                    Keys.onBacktabPressed: event => {
                                        event.accepted = true;
                                        powerRow.handleBacktab();
                                    }
                                    Keys.onEscapePressed: {
                                        text = "";
                                        lockWin.pendingSubmit = false;
                                        lockWin.localErrorCleared = true;
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.IBeamCursor
                                    onClicked: pwInput.forceActiveFocus()
                                }

                                Text {
                                    anchors.centerIn: parent
                                    visible: pwInput.text.length === 0 && lockWin.submittedDotCount === 0
                                    text: lockWin.isError ? "Try again..." : "Enter password..."
                                    color: lockWin.isError ? Theme.error : Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 13
                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                }

                                Row {
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: width > parent.width ? (parent.width - width) : Math.round((parent.width - width) / 2)
                                    spacing: 5
                                    Behavior on x { SpringAnimation { spring: 9.0; damping: 0.45; epsilon: 0.1 } }

                                    Repeater {
                                        model: pwDotsModel
                                        delegate: Item {
                                            id: dotCell
                                            required property int shapeKind
                                            required property bool morphed
                                            required property int index

                                            width: morphed ? 8 : 15
                                            height: 16
                                            anchors.verticalCenter: parent.verticalCenter
                                            Behavior on width { SpringAnimation { spring: 9.0; damping: 0.45; epsilon: 0.05 } }

                                            property bool popped: false
                                            Component.onCompleted: popped = true

                                            Timer {
                                                interval: 340
                                                running: !dotCell.morphed
                                                onTriggered: {
                                                    if (dotCell.index >= 0 && dotCell.index < pwDotsModel.count) {
                                                        pwDotsModel.setProperty(dotCell.index, "morphed", true);
                                                    }
                                                }
                                            }

                                            Canvas {
                                                anchors.centerIn: parent
                                                width: 16
                                                height: 16
                                                property color fillColor: Theme.primary
                                                scale: (!dotCell.morphed && dotCell.popped) ? 1.0 : 0.25
                                                opacity: (!dotCell.morphed && dotCell.popped) ? 1.0 : 0.0
                                                visible: opacity > 0.02
                                                Behavior on scale { SpringAnimation { spring: 9.5; damping: 0.34; epsilon: 0.005 } }
                                                Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
                                                onFillColorChanged: requestPaint()
                                                Component.onCompleted: requestPaint()

                                                onPaint: {
                                                    const ctx = getContext("2d");
                                                    ctx.clearRect(0, 0, width, height);
                                                    const cx = width / 2, cy = height / 2;
                                                    ctx.fillStyle = fillColor;
                                                    ctx.beginPath();
                                                    const steps = dotCell.shapeKind === 2 ? 72 : 64;
                                                    for (let i = 0; i <= steps; i++) {
                                                        const t = (i / steps) * Math.PI * 2;
                                                        let px = cx, py = cy;
                                                        if (dotCell.shapeKind === 0) {
                                                            const r = 5.4 + 1.9 * Math.cos(4 * t);
                                                            px = cx + r * Math.cos(t); py = cy + r * Math.sin(t);
                                                        } else if (dotCell.shapeKind === 1) {
                                                            const c = Math.cos(t), s = Math.sin(t);
                                                            const r = 6.8 / Math.pow(Math.pow(Math.abs(c), 1.45) + Math.pow(Math.abs(s), 1.45), 1 / 1.45);
                                                            px = cx + r * c; py = cy + r * s;
                                                        } else if (dotCell.shapeKind === 2) {
                                                            const r = 5.7 + 1.3 * Math.cos(6 * t);
                                                            px = cx + r * Math.cos(t); py = cy + r * Math.sin(t);
                                                        } else if (dotCell.shapeKind === 3) {
                                                            const r = 5.5 + 1.7 * Math.cos(3 * t - Math.PI / 2);
                                                            px = cx + r * Math.cos(t); py = cy + r * Math.sin(t);
                                                        } else {
                                                            const c = Math.cos(t), s = Math.sin(t);
                                                            const r = 6.2 / Math.pow(Math.pow(Math.abs(c), 4) + Math.pow(Math.abs(s), 4), 0.25);
                                                            px = cx + r * c; py = cy + r * s;
                                                        }
                                                        if (i === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
                                                    }
                                                    ctx.closePath();
                                                    ctx.fill();
                                                }
                                            }

                                            Rectangle {
                                                anchors.centerIn: parent
                                                width: 7
                                                height: 7
                                                radius: 3.5
                                                color: Theme.fgSurface
                                                scale: dotCell.morphed ? 1.0 : 0.2
                                                opacity: dotCell.morphed ? 1.0 : 0.0
                                                Behavior on scale { SpringAnimation { spring: 9.0; damping: 0.42; epsilon: 0.005 } }
                                                Behavior on opacity { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                            }
                                        }
                                    }
                                }
                            }

                            // Submit button (morphs circle -> squircle + M3 arc spinner while authenticating)
                            Rectangle {
                                Layout.preferredWidth: 34
                                Layout.preferredHeight: 34
                                radius: lockWin.isBusyVisual ? 10 : 17
                                color: lockWin.isError
                                    ? Theme.error
                                    : ((pwInput.text.length > 0 || lockWin.submittedDotCount > 0 || lockWin.isBusyVisual) ? Theme.primary : Theme.surfaceContainerHighest)
                                scale: subM.pressed ? 0.90 : 1.0
                                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                Text {
                                    visible: !lockWin.isBusyVisual
                                    anchors.centerIn: parent
                                    text: lockWin.isError ? "󰀦" : "󰁔"
                                    color: lockWin.isError
                                        ? Theme.fgError
                                        : ((pwInput.text.length > 0 || lockWin.submittedDotCount > 0) ? Theme.fgPrimary : Theme.fgSurfaceVariant)
                                    font.family: Theme.fontMono
                                    font.pixelSize: 16
                                }

                                // Pixel-centered Material 3 arc spinner (visible while PAM verifies)
                                Canvas {
                                    id: spinnerArc
                                    visible: lockWin.isBusyVisual
                                    anchors.centerIn: parent
                                    width: 18
                                    height: 18
                                    property color strokeColor: Theme.fgPrimary

                                    onStrokeColorChanged: requestPaint()
                                    onVisibleChanged: if (visible) requestPaint()
                                    Component.onCompleted: requestPaint()

                                    onPaint: {
                                        const ctx = getContext("2d");
                                        ctx.clearRect(0, 0, width, height);
                                        ctx.beginPath();
                                        ctx.arc(width / 2, height / 2, 6.5, 0, Math.PI * 1.45);
                                        ctx.strokeStyle = strokeColor;
                                        ctx.lineWidth = 2.2;
                                        ctx.lineCap = "round";
                                        ctx.stroke();
                                    }

                                    RotationAnimator on rotation {
                                        from: 0
                                        to: 360
                                        duration: 700
                                        loops: Animation.Infinite
                                        running: lockWin.isBusyVisual
                                    }
                                }

                                MouseArea {
                                    id: subM
                                    anchors.fill: parent
                                    enabled: pwInput.text.length > 0
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: lockWin.submitPassword()
                                }
                            }
                        }
                    }

                    // Subtle indicator when auto-lock is still in the activity-unlock grace window
                    Rectangle {
                        visible: lockWin.inGrace && lockWin.isLocked && !lockWin.unlocking
                        Layout.alignment: Qt.AlignHCenter
                        Layout.preferredHeight: 24
                        Layout.preferredWidth: graceHintRow.implicitWidth + 18
                        radius: 12
                        color: Theme.alpha(Theme.surfaceContainerHigh, 0.72)
                        border.width: 1
                        border.color: Theme.glassBorder

                        RowLayout {
                            id: graceHintRow
                            anchors.centerIn: parent
                            spacing: 6

                            Text {
                                text: "󰌾"
                                color: Theme.primary
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                            }

                            Text {
                                text: "Move mouse or press any key to stay unlocked…"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                            }
                        }
                    }

                    // Smoothly animated M3 status / error chip ("Unlocking..." or error)
                    Rectangle {
                        visible: lockWin.statusMessage.length > 0
                        Layout.alignment: Qt.AlignHCenter
                        Layout.maximumWidth: authCol.width
                        Layout.preferredHeight: 26
                        Layout.preferredWidth: Math.min(authCol.width, statusRow.implicitWidth + 20)
                        radius: 13
                        color: lockWin.isError
                            ? Theme.alpha(Theme.error, 0.2)
                            : Theme.alpha(Theme.primaryContainer, 0.65)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            id: statusRow
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.leftMargin: 10
                            anchors.rightMargin: 10
                            spacing: 6

                            Text {
                                text: lockWin.isError ? "󰀦" : "󰌾"
                                color: lockWin.isError ? Theme.error : Theme.fgPrimaryContainer
                                font.family: Theme.fontMono
                                font.pixelSize: 12
                            }

                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: lockWin.statusMessage
                                color: lockWin.isError ? Theme.error : Theme.fgPrimaryContainer
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.Medium
                            }
                        }
                    }
                }
            }
        }

        // Compact frosted MPRIS Media Player card (bottom-left)
        Rectangle {
            id: lockMedia
            readonly property var m: Core.media || ({})
            readonly property bool hasPlayer: Boolean(m.hasPlayer)
            readonly property bool isPlaying: Boolean(m.isPlaying)
            readonly property string titleText: String(m.title || "")
            readonly property string artistText: String(m.artist || "")
            readonly property string artSource: m.localArtPath
                ? ("image://expressive/file/" + encodeURIComponent(String(m.localArtPath)))
                : ""

            visible: lockWin.showFullUi && hasPlayer
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            anchors.leftMargin: 28
            anchors.bottomMargin: 24
            z: 5
            width: Math.min(340, Math.max(248, lockMediaRow.implicitWidth + 20))
            height: 62
            radius: 20
            color: Theme.alpha(Theme.surfaceContainer, 0.78)
            border.width: 1
            border.color: Theme.glassBorder
            clip: true

            // Swallow clicks on card body so they never trigger curtain unlock
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
            }

            RowLayout {
                id: lockMediaRow
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                spacing: 10

                ClippingRect {
                    Layout.preferredWidth: 44
                    Layout.preferredHeight: 44
                    radius: 11
                    color: Theme.primaryContainer

                    Image {
                        id: lockMediaArtImg
                        anchors.fill: parent
                        source: lockMedia.artSource
                        sourceSize.width: 96
                        sourceSize.height: 96
                        asynchronous: true
                        fillMode: Image.PreserveAspectCrop
                        visible: lockMedia.artSource.length > 0 && status === Image.Ready
                        smooth: true
                    }
                    Text {
                        anchors.centerIn: parent
                        visible: lockMedia.artSource.length === 0 || lockMediaArtImg.status !== Image.Ready
                        text: "󰎆"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontMono
                        font.pixelSize: 18
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 80
                    Layout.maximumWidth: 164
                    spacing: 1

                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: lockMedia.titleText.length > 0 ? lockMedia.titleText : "Now playing"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        visible: lockMedia.artistText.length > 0
                        text: lockMedia.artistText
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                    }
                }

                RowLayout {
                    spacing: 4

                    Rectangle {
                        Layout.preferredWidth: 28
                        Layout.preferredHeight: 28
                        radius: 14
                        color: lmPrevM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                        scale: lmPrevM.pressed ? 0.9 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Text { anchors.centerIn: parent; text: "󰒮"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                        MouseArea { id: lmPrevM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.prev") }
                    }

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 32
                        radius: lockMedia.isPlaying ? 10 : 16
                        color: Theme.primary
                        scale: lmPlayM.pressed ? 0.9 : (lmPlayM.containsMouse ? 1.06 : 1.0)
                        Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                        Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                        Text { anchors.centerIn: parent; text: lockMedia.isPlaying ? "󰏤" : "󰐊"; color: Theme.fgPrimary; font.family: Theme.fontMono; font.pixelSize: 15 }
                        MouseArea { id: lmPlayM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.togglePlay") }
                    }

                    Rectangle {
                        Layout.preferredWidth: 28
                        Layout.preferredHeight: 28
                        radius: 14
                        color: lmNextM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                        scale: lmNextM.pressed ? 0.9 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Text { anchors.centerIn: parent; text: "󰒭"; color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 14 }
                        MouseArea { id: lmNextM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.next") }
                    }
                }
            }
        }

        // Subtle unlock hint pill for passwordless curtain mode (bottom-center)
        Rectangle {
            id: curtainHintPill
            visible: lockWin.showFullUi && !lockWin.requirePassword
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 30
            z: 4
            height: 36
            width: curtainHintRow.implicitWidth + 28
            radius: height / 2
            color: curtainHintM.containsMouse
                ? Theme.alpha(Theme.surfaceContainerHigh, 0.86)
                : Theme.alpha(Theme.surfaceContainer, 0.72)
            border.width: 1
            border.color: curtainHintM.containsMouse ? Theme.primary : Theme.glassBorder
            scale: curtainHintM.pressed ? 0.96 : (curtainHintM.containsMouse ? 1.02 : 1.0)
            Behavior on color { ColorAnimation { duration: Motion.fast } }
            Behavior on border.color { ColorAnimation { duration: Motion.fast } }
            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

            RowLayout {
                id: curtainHintRow
                anchors.centerIn: parent
                spacing: 8

                Text {
                    text: "󰌿"
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 14
                }
                Text {
                    text: "Click or press Enter / Space to unlock"
                    color: Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }
            }

            MouseArea {
                id: curtainHintM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: lockWin.unlockDirect()
            }
        }

        // Bottom-right circular power icon pills (with "Are you sure?" confirmation bubble)
        RowLayout {
            id: powerRow
            visible: lockWin.showFullUi
            anchors.bottom: parent.bottom
            anchors.right: parent.right
            anchors.bottomMargin: 24
            anchors.rightMargin: 28
            z: 5
            spacing: 10

            property string pendingAction: ""
            property int focusedIndex: -1
            property bool confirmFocused: false

            function runAction(action) {
                powerRow.pendingAction = "";
                powerRow.confirmFocused = false;
                powerRow.focusedIndex = -1;
                if (action === "suspend") Core.dispatch("session.suspend", {});
                else if (action === "reboot") Core.dispatch("session.reboot", {});
                else if (action === "poweroff") Core.dispatch("session.poweroff", {});
            }

            function handleTab() {
                if (powerRow.pendingAction !== "") {
                    if (!powerRow.confirmFocused) {
                        powerRow.confirmFocused = true;
                        confirmDismissTimer.restart();
                        return;
                    }
                    powerRow.pendingAction = "";
                    powerRow.confirmFocused = false;
                }
                if (powerRow.focusedIndex < 2) {
                    powerRow.focusedIndex += 1;
                } else {
                    powerRow.focusedIndex = -1;
                }
                if (powerRow.focusedIndex === -1) {
                    lockWin.focusPrimaryTarget();
                } else {
                    powerRow.forceActiveFocus();
                }
            }

            function handleBacktab() {
                if (powerRow.pendingAction !== "") {
                    if (powerRow.confirmFocused) {
                        powerRow.confirmFocused = false;
                        confirmDismissTimer.restart();
                        return;
                    }
                    powerRow.pendingAction = "";
                    powerRow.confirmFocused = false;
                }
                if (powerRow.focusedIndex === -1) {
                    powerRow.focusedIndex = 2;
                } else if (powerRow.focusedIndex > 0) {
                    powerRow.focusedIndex -= 1;
                } else {
                    powerRow.focusedIndex = -1;
                }
                if (powerRow.focusedIndex === -1) {
                    lockWin.focusPrimaryTarget();
                } else {
                    powerRow.forceActiveFocus();
                }
            }

            function handleEnter() {
                if (powerRow.focusedIndex < 0 || powerRow.focusedIndex >= 3) return;
                const actions = ["suspend", "reboot", "poweroff"];
                const action = actions[powerRow.focusedIndex];
                if (powerRow.pendingAction === action) {
                    if (powerRow.confirmFocused) {
                        powerRow.runAction(action);
                    } else {
                        confirmDismissTimer.restart();
                    }
                } else {
                    powerRow.pendingAction = action;
                    powerRow.confirmFocused = false;
                    confirmDismissTimer.restart();
                }
            }

            Keys.onTabPressed: event => {
                event.accepted = true;
                powerRow.handleTab();
            }
            Keys.onBacktabPressed: event => {
                event.accepted = true;
                powerRow.handleBacktab();
            }
            Keys.onReturnPressed: event => {
                event.accepted = true;
                powerRow.handleEnter();
            }
            Keys.onEnterPressed: event => {
                event.accepted = true;
                powerRow.handleEnter();
            }
            Keys.onSpacePressed: event => {
                event.accepted = true;
                powerRow.handleEnter();
            }
            Keys.onEscapePressed: event => {
                event.accepted = true;
                powerRow.pendingAction = "";
                powerRow.confirmFocused = false;
                powerRow.focusedIndex = -1;
                lockWin.focusPrimaryTarget();
            }

            Timer {
                id: confirmDismissTimer
                interval: 5000
                onTriggered: {
                    powerRow.pendingAction = "";
                    powerRow.confirmFocused = false;
                }
            }

            Repeater {
                model: [
                    { icon: "󰤄", action: "suspend", label: "Sleep" },
                    { icon: "󰜉", action: "reboot", label: "Restart" },
                    { icon: "󰐥", action: "poweroff", label: "Shut down" }
                ]

                delegate: Rectangle {
                    id: powerPill
                    required property var modelData
                    required property int index
                    readonly property bool isDanger: modelData.action === "poweroff"
                    readonly property bool confirming: powerRow.pendingAction === modelData.action
                    readonly property bool isFocused: powerRow.focusedIndex === index
                    Layout.preferredWidth: 40
                    Layout.preferredHeight: 40
                    radius: pm.pressed ? 12 : 20
                    color: (pm.containsMouse || confirming || isFocused)
                        ? (isDanger ? Theme.error : Theme.primaryContainer)
                        : Theme.alpha(Theme.surfaceContainerHigh, 0.8)
                    border.width: isFocused ? 2 : 1
                    border.color: isFocused ? (isDanger ? Theme.fgError : Theme.primary) : Theme.glassBorder
                    scale: pm.pressed ? 0.92 : 1.0
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { NumberAnimation { duration: Motion.fast } }

                    Text {
                        anchors.centerIn: parent
                        text: powerPill.modelData.icon
                        color: (pm.containsMouse || powerPill.confirming || powerPill.isFocused) && powerPill.isDanger
                            ? Theme.fgError
                            : Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 17
                    }

                    MouseArea {
                        id: pm
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            if (powerPill.confirming) {
                                powerRow.pendingAction = "";
                                confirmDismissTimer.stop();
                            } else {
                                powerRow.pendingAction = powerPill.modelData.action;
                                powerRow.confirmFocused = false;
                                confirmDismissTimer.restart();
                            }
                        }
                    }

                    // "Are you sure?" confirmation bubble above the pill
                    Rectangle {
                        anchors.right: parent.right
                        anchors.bottom: parent.top
                        anchors.bottomMargin: 10
                        width: confirmCol.implicitWidth + 24
                        height: confirmCol.implicitHeight + 20
                        radius: 18
                        color: Theme.glassSurfaceHigh
                        border.width: 1
                        border.color: Theme.glassBorder

                        visible: opacity > 0.01
                        opacity: powerPill.confirming ? 1.0 : 0.0
                        scale: powerPill.confirming ? 1.0 : 0.88
                        transformOrigin: Item.BottomRight
                        Behavior on opacity { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        ColumnLayout {
                            id: confirmCol
                            anchors.centerIn: parent
                            spacing: 8

                            Text {
                                Layout.alignment: Qt.AlignHCenter
                                text: "Are you sure?"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }

                            Rectangle {
                                readonly property bool isConfirmFocused: powerPill.confirming && powerRow.confirmFocused
                                Layout.alignment: Qt.AlignHCenter
                                Layout.preferredHeight: 34
                                Layout.preferredWidth: confirmRow.implicitWidth + 28
                                radius: confirmM.pressed ? 12 : 17
                                color: powerPill.isDanger
                                    ? (confirmM.containsMouse ? Qt.lighter(Theme.error, 1.12) : Theme.error)
                                    : (confirmM.containsMouse ? Qt.lighter(Theme.primary, 1.12) : Theme.primary)
                                border.width: isConfirmFocused ? 2 : 0
                                border.color: Theme.fgSurface
                                scale: isConfirmFocused ? 1.04 : 1.0
                                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Behavior on radius { NumberAnimation { duration: Motion.fast } }

                                RowLayout {
                                    id: confirmRow
                                    anchors.centerIn: parent
                                    spacing: 7

                                    Text {
                                        text: powerPill.modelData.icon
                                        color: powerPill.isDanger ? Theme.fgError : Theme.fgPrimary
                                        font.family: Theme.fontMono
                                        font.pixelSize: 15
                                    }
                                    Text {
                                        text: powerPill.modelData.label
                                        color: powerPill.isDanger ? Theme.fgError : Theme.fgPrimary
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                        font.weight: Font.DemiBold
                                    }
                                }

                                MouseArea {
                                    id: confirmM
                                    anchors.fill: parent
                                    enabled: powerPill.confirming
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: powerRow.runAction(powerPill.modelData.action)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
