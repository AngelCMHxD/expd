import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets
import "../theme"
import "../services"

// M3 Expressive Screen Color Picker (Super+C)
// Freezes the output with grim, caches RGBA pixel data in-memory for 144fps
// live 11x11 pixel loupe inspection, and copies HEX / RGB / HSL via wl-copy.
PanelWindow {
    id: pickerWin

    required property var modelData
    screen: modelData

    readonly property bool isOpen: ShellState.activeOverlay === "colorpicker"
    property bool windowVisible: false
    property int captureSeq: 0
    property string tmpFile: ""
    property string freezePath: ""
    property string errorMsg: ""

    // Cached RGBA pixel buffer for instant zero-subprocess sampling
    property var pixelData: null
    property int pixelW: 0
    property int pixelH: 0

    // Cursor & currently sampled color state
    property real cursorX: width / 2
    property real cursorY: height / 2
    property int curR: 255
    property int curG: 255
    property int curB: 255
    property string curHex: "#FFFFFF"
    property string curRgb: "rgb(255, 255, 255)"
    property string curHsl: "hsl(0, 0%, 100%)"
    property bool hasSample: false
    property bool hasPointerPos: false
    property string copiedBadge: ""

    readonly property int gridCount: 9
    readonly property int gridHalf: 4
    readonly property int cellPx: 11
    readonly property int loupeSize: 92

    visible: windowVisible

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    exclusiveZone: -1
    color: "transparent"

    WlrLayershell.namespace: "expressive-colorpicker"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: isOpen ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    function toHex(r, g, b) {
        function h(v) {
            const s = Math.max(0, Math.min(255, v)).toString(16).toUpperCase();
            return s.length < 2 ? "0" + s : s;
        }
        return "#" + h(r) + h(g) + h(b);
    }

    function toHsl(r, g, b) {
        const rn = r / 255, gn = g / 255, bn = b / 255;
        const max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn);
        const l = (max + min) / 2;
        let h = 0, s = 0;
        if (max !== min) {
            const d = max - min;
            s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
            if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
            else if (max === gn) h = (bn - rn) / d + 2;
            else h = (rn - gn) / d + 4;
            h /= 6;
        }
        return "hsl(" + Math.round(h * 360) + ", " + Math.round(s * 100) + "%, " + Math.round(l * 100) + "%)";
    }

    function hexToRgbTuple(hex) {
        const clean = String(hex || "#000000").replace("#", "");
        const n = parseInt(clean, 16);
        return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    }

    function formatColor(r, g, b, fmt) {
        if (fmt === "rgb") return "rgb(" + r + ", " + g + ", " + b + ")";
        if (fmt === "hsl") return toHsl(r, g, b);
        return toHex(r, g, b);
    }

    function formatHexInCurrent(hex) {
        const t = hexToRgbTuple(hex);
        return formatColor(t[0], t[1], t[2], ShellState.colorPickerFormat);
    }

    function currentFormatted() {
        return formatColor(curR, curG, curB, ShellState.colorPickerFormat);
    }

    function contrastColor(hexStr) {
        const c = Qt.color(hexStr);
        const lum = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
        return lum > 0.58 ? "#111827" : "#FFFFFF";
    }

    function cycleFormat() {
        const order = ["hex", "rgb", "hsl"];
        const idx = order.indexOf(ShellState.colorPickerFormat);
        ShellState.colorPickerFormat = order[(idx + 1) % order.length];
    }

    function sampleAt(mx, my) {
        cursorX = Math.max(0, Math.min(Math.max(0, pickerWin.width - 1), mx));
        cursorY = Math.max(0, Math.min(Math.max(0, pickerWin.height - 1), my));
        if (!pixelData || pixelW <= 0 || pixelH <= 0) return;

        const px = Math.max(0, Math.min(pixelW - 1, Math.round(cursorX)));
        const py = Math.max(0, Math.min(pixelH - 1, Math.round(cursorY)));
        const idx = (py * pixelW + px) * 4;
        curR = pixelData[idx];
        curG = pixelData[idx + 1];
        curB = pixelData[idx + 2];
        curHex = toHex(curR, curG, curB);
        curRgb = "rgb(" + curR + ", " + curG + ", " + curB + ")";
        curHsl = toHsl(curR, curG, curB);
        hasSample = true;
        loupeCanvas.requestPaint();
    }

    function copyColor(hexVal, formattedVal, keepOpen) {
        const hasCopy = ShellState.hasWlCopy;
        if (hasCopy) {
            Quickshell.execDetached(["wl-copy", "-n", formattedVal]);
        }
        ShellState.addPickedColor(hexVal);
        Notifications.pushMock(JSON.stringify({
            appName: "Color Picker",
            appIcon: "color-picker",
            summary: hasCopy ? ("Copied " + formattedVal) : ("Picked " + formattedVal),
            body: hasCopy ? (hexVal + " added to recent colors") : "Install wl-clipboard to copy colors to clipboard"
        }));
        if (keepOpen) {
            copiedBadge = hasCopy ? ("Copied " + formattedVal) : "Install wl-clipboard";
            badgeResetTimer.restart();
        } else {
            ShellState.closeOverlay();
        }
    }

    Timer {
        id: badgeResetTimer
        interval: 1400
        onTriggered: pickerWin.copiedBadge = ""
    }

    Process {
        id: freezeProc
        onExited: code => {
            if (!pickerWin.isOpen) return;
            if (code === 0) {
                pickerWin.errorMsg = "";
                pickerWin.freezePath = "file://" + pickerWin.tmpFile;
                samplerCanvas.loadImage(pickerWin.freezePath);
            } else {
                pickerWin.errorMsg = "Install `grim` & `wl-clipboard` to pick colors";
            }
            pickerWin.windowVisible = true;
            fadeIn.restart();
        }
    }

    onIsOpenChanged: {
        if (isOpen) {
            errorMsg = "";
            hasSample = false;
            hasPointerPos = false;
            copiedBadge = "";
            pixelData = null;
            cursorX = pickerWin.width > 0 ? pickerWin.width / 2 : 960;
            cursorY = pickerWin.height > 0 ? pickerWin.height / 2 : 540;
            rootItem.opacity = 0.0;

            const oldFile = tmpFile;
            captureSeq += 1;
            const outName = modelData ? modelData.name : "0";
            tmpFile = "/tmp/expressive-color-" + outName + "-" + captureSeq + ".png";

            if (freezeProc.running) freezeProc.running = false;
            freezeProc.command = [
                "sh", "-c",
                "rm -f \"$1\" && grim -o \"$2\" \"$3\"",
                "_", oldFile, outName, tmpFile
            ];
            freezeProc.running = true;
        } else {
            if (freezeProc.running) freezeProc.running = false;
            fadeOut.restart();
        }
    }

    Item {
        id: rootItem
        anchors.fill: parent
        focus: pickerWin.isOpen

        Keys.onEscapePressed: ShellState.closeOverlay()
        Keys.onTabPressed: event => {
            pickerWin.cycleFormat();
            event.accepted = true;
        }
        Keys.onReturnPressed: {
            if (pickerWin.hasSample) {
                pickerWin.copyColor(pickerWin.curHex, pickerWin.currentFormatted(), false);
            }
        }
        Keys.onPressed: event => {
            const step = (event.modifiers & Qt.ShiftModifier) ? 10 : 1;
            if (event.key === Qt.Key_Left) {
                pickerWin.hasPointerPos = true;
                pickerWin.sampleAt(pickerWin.cursorX - step, pickerWin.cursorY);
                event.accepted = true;
            } else if (event.key === Qt.Key_Right) {
                pickerWin.hasPointerPos = true;
                pickerWin.sampleAt(pickerWin.cursorX + step, pickerWin.cursorY);
                event.accepted = true;
            } else if (event.key === Qt.Key_Up) {
                pickerWin.hasPointerPos = true;
                pickerWin.sampleAt(pickerWin.cursorX, pickerWin.cursorY - step);
                event.accepted = true;
            } else if (event.key === Qt.Key_Down) {
                pickerWin.hasPointerPos = true;
                pickerWin.sampleAt(pickerWin.cursorX, pickerWin.cursorY + step);
                event.accepted = true;
            } else if (event.key === Qt.Key_Space) {
                pickerWin.cycleFormat();
                event.accepted = true;
            }
        }

        NumberAnimation {
            id: fadeIn
            target: rootItem
            property: "opacity"
            to: 1.0
            duration: Motion.fast
            easing.type: Easing.OutCubic
        }

        NumberAnimation {
            id: fadeOut
            target: rootItem
            property: "opacity"
            to: 0.0
            duration: 120
            easing.type: Easing.InCubic
            onStopped: {
                if (!pickerWin.isOpen) {
                    pickerWin.windowVisible = false;
                    if (pickerWin.freezePath) {
                        samplerCanvas.unloadImage(pickerWin.freezePath);
                    }
                    pickerWin.freezePath = "";
                    pickerWin.pixelData = null;
                    if (pickerWin.tmpFile) {
                        Quickshell.execDetached(["rm", "-f", pickerWin.tmpFile]);
                    }
                }
            }
        }

        // Frozen screen image
        Image {
            id: freezeImg
            anchors.fill: parent
            source: pickerWin.freezePath
            fillMode: Image.Stretch
            asynchronous: false
            cache: false
        }

        // Off-screen pixel sampler (reads RGBA buffer once per capture)
        Canvas {
            id: samplerCanvas
            width: pickerWin.width
            height: pickerWin.height
            opacity: 0.001
            enabled: false
            onImageLoaded: requestPaint()
            onPaint: {
                if (!pickerWin.freezePath || !isImageLoaded(pickerWin.freezePath)) return;
                if (width <= 0 || height <= 0) return;
                const ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                ctx.drawImage(pickerWin.freezePath, 0, 0, width, height);
                const imgData = ctx.getImageData(0, 0, width, height);
                pickerWin.pixelData = imgData.data;
                pickerWin.pixelW = width;
                pickerWin.pixelH = height;
                pickerWin.sampleAt(pickerWin.cursorX, pickerWin.cursorY);
            }
        }

        // Fullscreen pointer surface
        MouseArea {
            id: pickerMouse
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: Qt.CrossCursor

            onEntered: {
                rootItem.forceActiveFocus();
                if (mouseX > 0 || mouseY > 0) {
                    pickerWin.hasPointerPos = true;
                    pickerWin.sampleAt(mouseX, mouseY);
                }
            }
            onPositionChanged: mouse => {
                pickerWin.hasPointerPos = true;
                pickerWin.sampleAt(mouse.x, mouse.y);
            }
            onClicked: mouse => {
                if (!pickerWin.hasSample) return;
                const keepOpen = (mouse.button === Qt.RightButton) || Boolean(mouse.modifiers & Qt.ShiftModifier);
                pickerWin.copyColor(pickerWin.curHex, pickerWin.currentFormatted(), keepOpen);
            }
            onWheel: wheel => {
                pickerWin.cycleFormat();
                wheel.accepted = true;
            }
        }

        // Teardrop Magnifier Loupe + Floating Color Pill (follows cursor, 6-way edge/corner flip)
        Item {
            id: loupeGroup
            readonly property bool shouldShow: pickerWin.hasSample && pickerWin.hasPointerPos && (pickerMouse.containsMouse || Quickshell.screens.length === 1) && !dockHover.hovered
            opacity: shouldShow ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

            readonly property color bodyColor: ShellState.darkMode ? Theme.surfaceContainer : "#2A2422"
            readonly property color bodyFg: ShellState.darkMode ? Theme.fgSurface : "#F5F2F0"

            readonly property real pinRadius: 70
            readonly property real tipRadius: 10
            readonly property real tipOffset: (pinRadius - tipRadius) * Math.SQRT2  // exact 45° tangents so diagonal flips have perfectly horizontal/vertical edges
            readonly property real shadowPad: 16
            readonly property real canvasSize: (tipOffset + tipRadius + shadowPad) * 2

            readonly property real pillGap: 6
            readonly property real cursorGap: 24
            readonly property real pillH: 36
            readonly property real tipDist: tipOffset + tipRadius + cursorGap

            // Detect screen edge proximity for 6-way orientation (down, down-left, down-right, up, up-left, up-right)
            readonly property bool flipDown: (pickerWin.cursorY - tipDist - pinRadius - pillGap - pillH - 10) < 0
            readonly property bool nearLeft: (pickerWin.cursorX - pinRadius - 48) < 0
            readonly property bool nearRight: (pickerWin.cursorX + pinRadius + 48) > pickerWin.width

            // Target angle (in radians) from circle center toward the pointed tip
            readonly property real targetTipAngle: {
                if (flipDown) {
                    if (nearLeft) return -Math.PI * 0.75;   // tip top-left
                    if (nearRight) return -Math.PI * 0.25;  // tip top-right
                    return -Math.PI * 0.5;                  // tip straight up
                } else {
                    if (nearLeft) return Math.PI * 0.75;    // tip bottom-left
                    if (nearRight) return Math.PI * 0.25;   // tip bottom-right
                    return Math.PI * 0.5;                   // tip straight down
                }
            }

            // Smoothly animated shortest-path angle so the teardrop pivots around the cursor
            property real tipAngle: Math.PI * 0.5
            onTargetTipAngleChanged: {
                if (!pickerWin.hasPointerPos) {
                    tipAngleAnim.stop();
                    tipAngle = targetTipAngle;
                    return;
                }
                let delta = targetTipAngle - tipAngle;
                while (delta > Math.PI) delta -= 2 * Math.PI;
                while (delta < -Math.PI) delta += 2 * Math.PI;
                tipAngleAnim.stop();
                tipAngleAnim.from = tipAngle;
                tipAngleAnim.to = tipAngle + delta;
                tipAngleAnim.start();
            }

            NumberAnimation {
                id: tipAngleAnim
                target: loupeGroup
                property: "tipAngle"
                duration: 220
                easing.type: Easing.OutCubic
            }

            property real pillSide: flipDown ? 1.0 : -1.0
            Behavior on pillSide {
                enabled: pickerWin.hasPointerPos
                NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
            }

            // Circle center in screen coordinates so the teardrop tip points right at (cursorX, cursorY)
            readonly property real screenCx: Math.max(pinRadius + 8, Math.min(pickerWin.width - pinRadius - 8, pickerWin.cursorX - tipDist * Math.cos(tipAngle)))
            readonly property real screenCy: Math.max(pinRadius + 8, Math.min(pickerWin.height - pinRadius - 8, pickerWin.cursorY - tipDist * Math.sin(tipAngle)))

            // Teardrop body + chevrons + circular pixel loupe
            Item {
                id: teardropContainer
                x: loupeGroup.screenCx - width / 2
                y: loupeGroup.screenCy - height / 2
                width: loupeGroup.canvasSize
                height: loupeGroup.canvasSize

                // Static teardrop Canvas rotated on the GPU (zero repaints during animation)
                Canvas {
                    id: teardropBg
                    anchors.fill: parent
                    rotation: (loupeGroup.tipAngle - Math.PI / 2) * 180 / Math.PI
                    property color fillCol: loupeGroup.bodyColor
                    onFillColChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.clearRect(0, 0, width, height);

                        const cx = width / 2;
                        const cy = height / 2;
                        const R = loupeGroup.pinRadius;
                        const d = loupeGroup.tipOffset;
                        const r = loupeGroup.tipRadius;
                        const theta = Math.acos((R - r) / d);

                        ctx.save();
                        ctx.translate(cx, cy);

                        ctx.shadowColor = "rgba(0, 0, 0, 0.38)";
                        ctx.shadowBlur = 14;
                        ctx.shadowOffsetX = 0;
                        ctx.shadowOffsetY = 2;

                        ctx.beginPath();
                        ctx.arc(0, 0, R, Math.PI / 2 + theta, Math.PI / 2 - theta, false);
                        ctx.arc(0, d, r, Math.PI / 2 - theta, Math.PI / 2 + theta, false);
                        ctx.closePath();

                        ctx.fillStyle = loupeGroup.bodyColor;
                        ctx.fill();

                        ctx.shadowColor = "transparent";
                        ctx.shadowBlur = 0;
                        ctx.shadowOffsetY = 0;

                        ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
                        ctx.lineWidth = 1;
                        ctx.stroke();
                        ctx.restore();
                    }
                }

                // Static upright directional chevrons (never rotated, painted once)
                Canvas {
                    id: chevronOverlay
                    anchors.fill: parent
                    property color chevCol: loupeGroup.bodyFg
                    onChevColChanged: requestPaint()
                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.clearRect(0, 0, width, height);

                        const cx = width / 2;
                        const cy = height / 2;
                        const chevR = 60.5;
                        const sz = 4.2;

                        ctx.save();
                        ctx.translate(cx, cy);
                        ctx.strokeStyle = loupeGroup.bodyFg;
                        ctx.lineWidth = 2.0;
                        ctx.lineCap = "round";
                        ctx.lineJoin = "round";

                        const dirs = [
                            { x: 0, y: -chevR, rot: 0 },              // Up ^
                            { x: chevR, y: 0, rot: Math.PI / 2 },     // Right >
                            { x: 0, y: chevR, rot: Math.PI },         // Down v
                            { x: -chevR, y: 0, rot: -Math.PI / 2 }    // Left <
                        ];
                        for (let i = 0; i < dirs.length; i++) {
                            ctx.save();
                            ctx.translate(dirs[i].x, dirs[i].y);
                            ctx.rotate(dirs[i].rot);
                            ctx.beginPath();
                            ctx.moveTo(-sz, sz * 0.55);
                            ctx.lineTo(0, -sz * 0.55);
                            ctx.lineTo(sz, sz * 0.55);
                            ctx.stroke();
                            ctx.restore();
                        }
                        ctx.restore();
                    }
                }

                // Crisp white ring surrounding the circular pixel lens
                Rectangle {
                    id: loupeRing
                    anchors.centerIn: parent
                    width: pickerWin.loupeSize + 10
                    height: pickerWin.loupeSize + 10
                    radius: width / 2
                    color: "#FFFFFF"

                    ClippingRectangle {
                        anchors.centerIn: parent
                        width: pickerWin.loupeSize
                        height: pickerWin.loupeSize
                        radius: width / 2
                        color: "transparent"

                        Canvas {
                            id: loupeCanvas
                            anchors.fill: parent
                            onPaint: {
                                const ctx = getContext("2d");
                                ctx.clearRect(0, 0, width, height);
                                if (!pickerWin.pixelData || pickerWin.pixelW <= 0 || pickerWin.pixelH <= 0) return;

                                const cx = Math.round(pickerWin.cursorX);
                                const cy = Math.round(pickerWin.cursorY);
                                const half = pickerWin.gridHalf;
                                const stepX = width / pickerWin.gridCount;
                                const stepY = height / pickerWin.gridCount;

                                for (let gy = -half; gy <= half; gy++) {
                                    const sy = Math.max(0, Math.min(pickerWin.pixelH - 1, cy + gy));
                                    for (let gx = -half; gx <= half; gx++) {
                                        const sx = Math.max(0, Math.min(pickerWin.pixelW - 1, cx + gx));
                                        const idx = (sy * pickerWin.pixelW + sx) * 4;
                                        const r = pickerWin.pixelData[idx];
                                        const g = pickerWin.pixelData[idx + 1];
                                        const b = pickerWin.pixelData[idx + 2];
                                        ctx.fillStyle = "rgb(" + r + "," + g + "," + b + ")";
                                        ctx.fillRect((gx + half) * stepX, (gy + half) * stepY, Math.ceil(stepX), Math.ceil(stepY));
                                    }
                                }

                                // Crisp subtle pixel grid lines
                                ctx.strokeStyle = "rgba(255, 255, 255, 0.28)";
                                ctx.lineWidth = 1;
                                for (let i = 1; i < pickerWin.gridCount; i++) {
                                    const px = Math.round(i * stepX) + 0.5;
                                    const py = Math.round(i * stepY) + 0.5;
                                    ctx.beginPath();
                                    ctx.moveTo(px, 0);
                                    ctx.lineTo(px, height);
                                    ctx.stroke();
                                    ctx.beginPath();
                                    ctx.moveTo(0, py);
                                    ctx.lineTo(width, py);
                                    ctx.stroke();
                                }

                                // Center pixel rounded white outline
                                const midX = half * stepX;
                                const midY = half * stepY;
                                const pad = 1.0;
                                const rw = stepX - pad * 2;
                                const rh = stepY - pad * 2;
                                const rr = 2.5;
                                const rx = midX + pad;
                                const ry = midY + pad;

                                ctx.beginPath();
                                ctx.moveTo(rx + rr, ry);
                                ctx.lineTo(rx + rw - rr, ry);
                                ctx.quadraticCurveTo(rx + rw, ry, rx + rw, ry + rr);
                                ctx.lineTo(rx + rw, ry + rh - rr);
                                ctx.quadraticCurveTo(rx + rw, ry + rh, rx + rw - rr, ry + rh);
                                ctx.lineTo(rx + rr, ry + rh);
                                ctx.quadraticCurveTo(rx, ry + rh, rx, ry + rh - rr);
                                ctx.lineTo(rx, ry + rr);
                                ctx.quadraticCurveTo(rx, ry, rx + rr, ry);
                                ctx.closePath();

                                ctx.strokeStyle = "#FFFFFF";
                                ctx.lineWidth = 2.5;
                                ctx.stroke();
                            }
                        }
                    }
                }
            }

            // Floating hex / color value pill above (or below when flipped) the teardrop
            Item {
                id: hudPillWrapper
                width: hudPill.width + 16
                height: hudPill.height + 16
                x: Math.max(4, Math.min(pickerWin.width - width - 4, loupeGroup.screenCx - width / 2))
                y: loupeGroup.screenCy + loupeGroup.pillSide * (loupeGroup.pinRadius + loupeGroup.pillGap + hudPill.height / 2) - height / 2

                // Soft pill drop shadow
                Rectangle {
                    anchors.centerIn: hudPill
                    anchors.verticalCenterOffset: 3
                    width: hudPill.width + 2
                    height: hudPill.height + 2
                    radius: height / 2
                    color: Qt.rgba(0, 0, 0, 0.28)
                }

                Rectangle {
                    id: hudPill
                    anchors.centerIn: parent
                    width: Math.max(106, hudPillText.implicitWidth + 30)
                    height: loupeGroup.pillH
                    radius: height / 2
                    color: loupeGroup.bodyColor
                    border.width: 1
                    border.color: Qt.rgba(1, 1, 1, 0.08)

                    Text {
                        id: hudPillText
                        anchors.centerIn: parent
                        text: pickerWin.currentFormatted()
                        color: loupeGroup.bodyFg
                        font.family: Theme.fontMono
                        font.pixelSize: 14
                        font.weight: Font.Medium
                        font.letterSpacing: 0.4
                    }
                }
            }
        }

        // Compact color format preview tooltip centered above the toolbar while hovering the toolbar
        Rectangle {
            id: dockFormatPreview
            anchors.horizontalCenter: bottomDock.horizontalCenter
            anchors.bottom: bottomDock.top
            anchors.bottomMargin: 10
            width: Math.max(106, dockPreviewRow.implicitWidth + 28)
            height: loupeGroup.pillH
            radius: height / 2
            color: loupeGroup.bodyColor
            border.width: 1
            border.color: Qt.rgba(1, 1, 1, 0.08)

            opacity: (dockHover.hovered && pickerWin.hasSample) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            Behavior on width { NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }

            Row {
                id: dockPreviewRow
                anchors.centerIn: parent
                spacing: 8

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 12
                    height: 12
                    radius: 6
                    color: pickerWin.curHex
                    border.width: 1
                    border.color: Qt.rgba(1, 1, 1, 0.35)
                }

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: pickerWin.formatColor(
                        pickerWin.curR,
                        pickerWin.curG,
                        pickerWin.curB,
                        bottomDock.hoveredFormat.length > 0 ? bottomDock.hoveredFormat : ShellState.colorPickerFormat
                    )
                    color: loupeGroup.bodyFg
                    font.family: Theme.fontMono
                    font.pixelSize: 13
                    font.weight: Font.Medium
                    font.letterSpacing: 0.4
                }
            }
        }

        // Bottom floating M3 Expressive toolbar (format pills + recent swatches + hints)
        Rectangle {
            id: bottomDock
            property string hoveredFormat: ""
            visible: pickerMouse.containsMouse || dockHover.hovered || Quickshell.screens.length === 1
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 28
            implicitWidth: dockRow.implicitWidth + 24
            implicitHeight: dockRow.implicitHeight + 16
            radius: 26
            color: Theme.alpha(Theme.surfaceContainer, 0.94)
            border.width: 1.5
            border.color: Theme.alpha(Theme.outlineVariant, 0.8)

            // Reliable hover tracking across all child buttons & swatches
            HoverHandler {
                id: dockHover
                onHoveredChanged: {
                    if (!hovered) {
                        hoveredFormatClearTimer.stop();
                        bottomDock.hoveredFormat = "";
                    }
                }
            }

            // Debounce clearing hoveredFormat so crossing the 4px gap between buttons doesn't flicker
            Timer {
                id: hoveredFormatClearTimer
                interval: 140
                onTriggered: bottomDock.hoveredFormat = ""
            }

            // Catch clicks so dock interactions don't trigger pixel picking
            MouseArea {
                id: dockMouse
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.AllButtons
            }

            RowLayout {
                id: dockRow
                anchors.centerIn: parent
                spacing: 10

                // Format switcher pills (with gliding active indicator)
                Item {
                    id: fmtSwitcher
                    implicitWidth: fmtRow.implicitWidth
                    implicitHeight: 30

                    readonly property int activeIndex: Math.max(0, ["hex", "rgb", "hsl"].indexOf(ShellState.colorPickerFormat))
                    readonly property var activeItem: (fmtRepeater.count > activeIndex && fmtRow.width > 0)
                        ? fmtRepeater.itemAt(activeIndex)
                        : null

                    Rectangle {
                        id: fmtActivePill
                        x: fmtSwitcher.activeItem ? fmtSwitcher.activeItem.x : 0
                        y: 0
                        width: fmtSwitcher.activeItem ? fmtSwitcher.activeItem.width : 0
                        height: 30
                        radius: 15
                        color: Theme.primaryContainer
                        visible: width > 0

                        Behavior on x { enabled: pickerWin.windowVisible; SpringAnimation { spring: 10.0; damping: 0.68; epsilon: 0.4 } }
                        Behavior on width { enabled: pickerWin.windowVisible; SpringAnimation { spring: 10.0; damping: 0.68; epsilon: 0.4 } }
                    }

                    Row {
                        id: fmtRow
                        spacing: 4
                        Repeater {
                            id: fmtRepeater
                            model: ["hex", "rgb", "hsl"]
                            delegate: Rectangle {
                                required property string modelData
                                readonly property bool active: ShellState.colorPickerFormat === modelData
                                implicitWidth: fmtLbl.implicitWidth + 18
                                implicitHeight: 30
                                radius: 15
                                color: (!active && fmtM.containsMouse) ? Theme.surfaceContainerHigh : "transparent"
                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                Text {
                                    id: fmtLbl
                                    anchors.centerIn: parent
                                    text: modelData.toUpperCase()
                                    color: active ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: active ? Font.Bold : Font.Medium
                                }

                                MouseArea {
                                    id: fmtM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onEntered: {
                                        hoveredFormatClearTimer.stop();
                                        bottomDock.hoveredFormat = modelData;
                                    }
                                    onExited: {
                                        if (bottomDock.hoveredFormat === modelData) {
                                            hoveredFormatClearTimer.restart();
                                        }
                                    }
                                    onClicked: ShellState.colorPickerFormat = modelData
                                }
                            }
                        }
                    }
                }

                // Divider when recent colors exist
                Rectangle {
                    visible: (ShellState.recentPickedColors || []).length > 0
                    width: 1
                    height: 22
                    color: Theme.outlineVariant
                }

                // Recent picked colors
                Row {
                    visible: (ShellState.recentPickedColors || []).length > 0
                    spacing: 6
                    Repeater {
                        model: ShellState.recentPickedColors || []
                        delegate: Rectangle {
                            required property string modelData
                            width: 24
                            height: 24
                            radius: 12
                            color: modelData
                            border.width: swatchM.containsMouse ? 2.5 : 1.5
                            border.color: swatchM.containsMouse ? Theme.primary : Theme.alpha(pickerWin.contrastColor(modelData), 0.35)
                            scale: swatchM.pressed ? 0.88 : (swatchM.containsMouse ? 1.12 : 1.0)
                            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                            MouseArea {
                                id: swatchM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: mouse => {
                                    const keepOpen = (mouse.button === Qt.RightButton) || Boolean(mouse.modifiers & Qt.ShiftModifier);
                                    pickerWin.copyColor(modelData, pickerWin.formatHexInCurrent(modelData), keepOpen);
                                }
                            }
                        }
                    }
                }

                Rectangle {
                    width: 1
                    height: 22
                    color: Theme.outlineVariant
                }

                // Status / Hint text
                Text {
                    text: pickerWin.copiedBadge.length > 0
                        ? pickerWin.copiedBadge
                        : "Click copy  •  Shift+Click multi  •  Tab format  •  Esc"
                    color: pickerWin.copiedBadge.length > 0 ? Theme.primary : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: pickerWin.copiedBadge.length > 0 ? Font.SemiBold : Font.Normal
                }
            }
        }

        // Error pill (only shown if grim failed)
        Rectangle {
            visible: pickerWin.errorMsg.length > 0
            anchors.centerIn: parent
            implicitWidth: errRow.implicitWidth + 32
            implicitHeight: Math.max(44, errRow.implicitHeight + 16)
            radius: Theme.radiusLarge
            color: Theme.error
            RowLayout {
                id: errRow
                anchors.centerIn: parent
                spacing: 10

                Text {
                    id: errTxt
                    textFormat: Text.StyledText
                    text: Theme.formatCode(pickerWin.errorMsg, Theme.fgError)
                    color: Theme.fgError
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }

                Rectangle {
                    visible: !ShellState.hasGrim && ShellState.hasPkexecPacman
                    Layout.preferredHeight: 26
                    Layout.preferredWidth: cpInstTxt.implicitWidth + 16
                    radius: 13
                    color: cpInstM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                    Text {
                        id: cpInstTxt
                        anchors.centerIn: parent
                        text: ShellState.isInstallingPackage("grim") ? "Installing…" : "󰇚 Install"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: cpInstM
                        anchors.fill: parent
                        hoverEnabled: true
                        enabled: !ShellState.installingDep
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ShellState.installDependencies(["grim", "wl-clipboard"], "grim & wl-clipboard")
                    }
                }
            }
        }
    }
}
