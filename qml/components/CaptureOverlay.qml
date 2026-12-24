import QtQuick
import QtQuick.Layouts
import Expressive 1.0
import "../theme"
import "capture"

// Lazy-loaded frozen-frame capture suite:
// - screenshot: region/fullscreen selection, full annotation suite (pen, highlighter, line,
//   arrow, rect, ellipse, text, number stamps, eraser, undo/redo, color popover, eyedropper),
//   lossless native-resolution QPainter baking on Copy/Save.
// - record: region/fullscreen selection + wf-recorder start.
// - colorpicker: teardrop 9x9 pixel loupe, 6-way edge flip, HEX/RGB/HSL dock, recent swatches.
LayerWindow {
    id: capWin

    property string mode: "screenshot" // "screenshot" | "record" | "colorpicker"
    readonly property string colorFormat: String((Core.config && Core.config.colorPickerFormat) || "hex")
    readonly property var recentColors: (Core.config && Core.config.recentColors) || []
    signal closedDone()

    readonly property string tmpPath: "/tmp/expressive-capture-frame.png"
    readonly property var cfg: Core.config || ({})
    readonly property string saveDir: String(cfg.screenshotDir || "~/Pictures/Screenshots")
    readonly property string saveFmt: String(cfg.screenshotFormat || "png")
    readonly property bool autoCopy: Boolean(cfg.screenshotCopyClipboard !== undefined ? cfg.screenshotCopyClipboard : true)
    readonly property bool instantShot: Boolean(cfg.screenshotInstant)
    readonly property bool windowSnap: cfg.screenshotWindowSnap !== undefined ? Boolean(cfg.screenshotWindowSnap) : true
    readonly property int delaySec: Number(cfg.screenshotDelaySec || 0)
    readonly property string moveKey: String(cfg.screenshotMoveKey || "shift")

    property bool ready: false
    property bool errorState: false
    property string frozenUrl: ""

    // One-shot toolbar retake delay state
    property bool delayPopupOpen: false
    property real retakeDelay: delaySec > 0 ? delaySec : 3.0

    // Selection rect in overlay coordinates
    property bool selecting: false
    property bool hasSelection: false
    property real startX: 0
    property real startY: 0
    property real selX: 0
    property real selY: 0
    property real selW: 0
    property real selH: 0

    // Window snapping hover state
    property var hoveredWindow: null
    property real snapGuidePad: 0

    NumberAnimation {
        id: snapGuideAnim
        target: capWin
        property: "snapGuidePad"
        from: 24
        to: 0
        duration: 180
        easing.type: Easing.OutCubic
    }

    function updateHoveredWindow(mx, my) {
        if (!windowSnap || mode === "colorpicker" || (mode !== "record" && activeTool !== "select") || hasSelection) {
            hoveredWindow = null;
            return;
        }
        const umb = Core.umbriel || ({});
        const wins = umb.windows || [];
        let best = null;
        let bestScore = -1;

        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            if (!w || !w.visible || w.minimized || w.tab_hidden) continue;
            if (!w.w || !w.h) continue;
            const lx = Math.max(0, Number(w.x || 0));
            const ly = Math.max(0, Number(w.y || 0));
            const rx = Math.min(root.width, Number(w.x || 0) + Number(w.w));
            const by = Math.min(root.height, Number(w.y || 0) + Number(w.h));
            const lw = rx - lx;
            const lh = by - ly;
            if (lw < 4 || lh < 4) continue;
            if (mx >= lx && mx <= rx && my >= ly && my <= by) {
                const score = (w.focused || w.active ? 2 : 0) + (w.floating ? 1 : 0);
                if (score > bestScore) {
                    bestScore = score;
                    best = { id: w.id || "", x: lx, y: ly, w: lw, h: lh };
                }
            }
        }

        if ((best && !hoveredWindow) || (!best && hoveredWindow) || (best && hoveredWindow && best.id !== hoveredWindow.id)) {
            hoveredWindow = best;
            if (best) snapGuideAnim.restart();
        }
    }

    // Expressive jiggly spring-smoothed visual coordinates for the cutout & border
    property bool springEnabled: true
    property real visX: selX
    property real visY: selY
    property real visW: selW
    property real visH: selH

    Behavior on visX { enabled: capWin.springEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
    Behavior on visY { enabled: capWin.springEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
    Behavior on visW { enabled: capWin.springEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
    Behavior on visH { enabled: capWin.springEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }

    // Annotation state
    property string activeTool: "select" // select | pen | highlighter | line | arrow | rect | ellipse | text | number | eraser | eyedrop
    property string prevToolBeforeEyedrop: "pen"
    property string activeColor: "#FF4D4F"
    property real strokeWidth: 4
    property bool colorPickerOpen: false
    property int nextStampNum: 1
    property var annotations: []
    property var redoStack: []
    property var currentStroke: null
    property bool shapeSpringEnabled: true
    property real visShapeX2: 0
    property real visShapeY2: 0
    Behavior on visShapeX2 { enabled: capWin.shapeSpringEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
    Behavior on visShapeY2 { enabled: capWin.shapeSpringEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
    onVisShapeX2Changed: if (currentStroke && !currentStroke.points) annoCanvas.requestPaint()
    onVisShapeY2Changed: if (currentStroke && !currentStroke.points) annoCanvas.requestPaint()

    readonly property var paletteColors: ["#FF4D4F", "#FAAD14", "#52C41A", "#1890FF", "#9254DE", "#FFFFFF", "#111827"]

    // Inline text annotation state
    property bool textInputActive: false
    property real textInputX: 0
    property real textInputY: 0

    // Loupe / color picker state
    property real hoverX: 0
    property real hoverY: 0
    property bool hasPointerPos: false
    property bool hasSample: false
    property string copiedBadge: ""
    property string pickedHex: "#FFFFFF"
    property int pickedR: 255
    property int pickedG: 255
    property int pickedB: 255
    property int loupeSize: 9
    property var loupeGrid: []
    readonly property bool showLoupe: ready && (mode === "colorpicker" || activeTool === "eyedrop")
    readonly property bool bottomBarNear: hasSelection && (selY + selH > root.height - 96)

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: "exclusive"
    scope: "expressive-capture"

    function contrastColor(hex) {
        const c = Qt.color(hex || "#000000");
        const luma = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
        return luma > 0.58 ? "#111827" : "#FFFFFF";
    }

    function toHex(r, g, b) {
        function h(v) {
            const s = Math.max(0, Math.min(255, Math.round(v))).toString(16).toUpperCase();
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

    function currentFormatted() {
        return formatColor(pickedR, pickedG, pickedB, colorFormat);
    }

    function setColorFormat(fmt) {
        if (colorFormat === fmt) return;
        Core.dispatch("capture.setColorFormat", { format: fmt });
    }

    function cycleColorFormat() {
        const order = ["hex", "rgb", "hsl"];
        const idx = order.indexOf(colorFormat);
        setColorFormat(order[(idx + 1) % order.length]);
    }

    function updateLoupe(mx, my) {
        const cx = Math.max(0, Math.min(Math.max(0, root.width - 1), mx));
        const cy = Math.max(0, Math.min(Math.max(0, root.height - 1), my));
        hoverX = cx;
        hoverY = cy;
        const info = Core.samplePixelInfo(Math.round(cx), Math.round(cy), Math.round(root.width), Math.round(root.height), 4);
        if (info && info.hex) {
            pickedHex = String(info.hex);
            pickedR = Number(info.r || 0);
            pickedG = Number(info.g || 0);
            pickedB = Number(info.b || 0);
            loupeSize = Number(info.size || 9);
            loupeGrid = info.grid || [];
            hasSample = true;
            teardropLoupe.requestLoupePaint();
        }
    }

    function undoAnnotation() {
        if (annotations.length === 0) return;
        const copy = annotations.slice();
        const popped = copy.pop();
        annotations = copy;
        const rcopy = redoStack.slice();
        rcopy.push(popped);
        redoStack = rcopy;
        annoCanvas.requestPaint();
    }

    function redoAnnotation() {
        if (redoStack.length === 0) return;
        const rcopy = redoStack.slice();
        const popped = rcopy.pop();
        redoStack = rcopy;
        const copy = annotations.slice();
        copy.push(popped);
        annotations = copy;
        annoCanvas.requestPaint();
    }

    function eraseNear(px, py) {
        const thresh = 20;
        const next = [];
        const removed = [];
        for (let i = 0; i < annotations.length; i++) {
            const s = annotations[i];
            let hit = false;
            if (s.points) {
                for (let j = 0; j < s.points.length; j++) {
                    if (Math.hypot(s.points[j][0] - px, s.points[j][1] - py) < thresh) { hit = true; break; }
                }
            } else if (s.x !== undefined && s.y !== undefined) {
                hit = Math.hypot(s.x - px, s.y - py) < thresh + 10;
            } else {
                const mx = (s.x1 + s.x2) / 2;
                const my = (s.y1 + s.y2) / 2;
                hit = Math.hypot(mx - px, my - py) < thresh + 12
                    || Math.hypot(s.x1 - px, s.y1 - py) < thresh
                    || Math.hypot(s.x2 - px, s.y2 - py) < thresh;
            }
            if (hit) removed.push(s);
            else next.push(s);
        }
        if (removed.length > 0) {
            annotations = next;
            redoStack = redoStack.concat(removed);
            annoCanvas.requestPaint();
        }
    }

    function commitTextInput() {
        const t = inlineTextInput.text.trim();
        if (t.length > 0) {
            const next = annotations.slice();
            next.push({
                tool: "text",
                color: activeColor,
                width: strokeWidth,
                size: strokeWidth <= 3 ? 18 : (strokeWidth <= 6 ? 24 : 32),
                x: textInputX,
                y: textInputY,
                text: t
            });
            annotations = next;
            redoStack = [];
            annoCanvas.requestPaint();
        }
        inlineTextInput.text = "";
        textInputActive = false;
        root.forceActiveFocus();
    }

    function closeClean() {
        freezeTimer.stop();
        retakeDelayTimer.stop();
        delayPopupOpen = false;
        if (mode === "colorpicker" && root.opacity > 0.05 && !fadeOut.running) {
            fadeOut.restart();
            return;
        }
        Core.clearFrozenFrame();
        closedDone();
    }

    function retakeWithDelay(secs) {
        delayPopupOpen = false;
        colorPickerOpen = false;
        if (textInputActive) commitTextInput();
        const ms = Math.max(80, Math.round(Math.max(0, secs) * 1000));
        ready = false;
        errorState = false;
        hasSelection = false;
        selecting = false;
        layerVisible = false;
        retakeDelayTimer.interval = ms;
        retakeDelayTimer.restart();
    }

    Timer {
        id: retakeDelayTimer
        repeat: false
        onTriggered: {
            const ok = Core.captureFreeze(capWin.tmpPath);
            capWin.layerVisible = true;
            if (ok) {
                capWin.frozenUrl = "file://" + capWin.tmpPath + "?t=" + Date.now();
                capWin.ready = true;
                capWin.updateLoupe(root.width / 2, root.height / 2);
                root.forceActiveFocus();
            } else {
                capWin.errorState = true;
            }
        }
    }

    function selectFullScreen() {
        selX = 0;
        selY = 0;
        selW = root.width;
        selH = root.height;
        hasSelection = true;
    }

    function commitScreenshot(doSave, doCopy) {
        if (textInputActive) commitTextInput();
        if (!hasSelection || selW < 2 || selH < 2) selectFullScreen();
        const saved = Core.saveCapturedRegion(
            Math.round(selX),
            Math.round(selY),
            Math.round(selW),
            Math.round(selH),
            Math.round(root.width),
            Math.round(root.height),
            doSave ? saveDir : "",
            saveFmt,
            doCopy,
            annotations
        );
        const msg = doSave && saved.length > 0
            ? (doCopy ? ("Saved & copied: " + saved) : ("Saved: " + saved))
            : "Copied screenshot to clipboard";
        Core.dispatch("capture.notify", { title: "Screenshot captured", body: msg });
        closedDone();
    }

    function commitRecord() {
        let geom = "";
        if (hasSelection && selW >= 8 && selH >= 8) {
            geom = Math.round(selX) + "," + Math.round(selY) + " " + Math.round(selW) + "x" + Math.round(selH);
        }
        Core.dispatch("capture.startRecord", { geometry: geom, dir: saveDir });
        closeClean();
    }

    function commitColorPick(keepOpen) {
        if (mode === "colorpicker") {
            const formatted = currentFormatted();
            Core.copyToClipboard(formatted);
            Core.dispatch("capture.addRecentColor", { hex: pickedHex });
            Core.dispatch("capture.notify", {
                title: "Copied " + formatted,
                body: pickedHex + " added to recent colors"
            });
            if (keepOpen) {
                copiedBadge = "Copied " + formatted;
                badgeResetTimer.restart();
            } else {
                closeClean();
            }
        } else {
            activeColor = pickedHex;
            activeTool = prevToolBeforeEyedrop || "pen";
        }
    }

    function copySwatchColor(hexVal, keepOpen) {
        const t = hexToRgbTuple(hexVal);
        const formatted = formatColor(t[0], t[1], t[2], colorFormat);
        Core.copyToClipboard(formatted);
        Core.dispatch("capture.addRecentColor", { hex: String(hexVal) });
        Core.dispatch("capture.notify", {
            title: "Copied " + formatted,
            body: String(hexVal).toUpperCase() + " added to recent colors"
        });
        if (keepOpen) {
            copiedBadge = "Copied " + formatted;
            badgeResetTimer.restart();
        } else {
            closeClean();
        }
    }

    Timer {
        id: badgeResetTimer
        interval: 1400
        onTriggered: capWin.copiedBadge = ""
    }

    Timer {
        id: freezeTimer
        interval: Math.max(16, capWin.mode === "screenshot" ? (capWin.delaySec * 1000) : 16)
        repeat: false
        onTriggered: {
            const ok = Core.captureFreeze(capWin.tmpPath);
            if (ok) {
                capWin.frozenUrl = "file://" + capWin.tmpPath + "?t=" + Date.now();
                capWin.ready = true;
                capWin.updateLoupe(root.width / 2, root.height / 2);
                if (capWin.mode === "colorpicker") {
                    root.opacity = 0.0;
                    fadeIn.restart();
                }
            } else {
                capWin.errorState = true;
            }
        }
    }

    Component.onCompleted: freezeTimer.start()

    Item {
        id: root
        anchors.fill: parent
        focus: true

        Keys.onEscapePressed: {
            if (capWin.textInputActive) {
                capWin.textInputActive = false;
                inlineTextInput.text = "";
            } else if (capWin.delayPopupOpen) {
                capWin.delayPopupOpen = false;
            } else if (capWin.colorPickerOpen) {
                capWin.colorPickerOpen = false;
            } else {
                capWin.closeClean();
            }
        }
        Keys.onReturnPressed: {
            if (capWin.textInputActive) capWin.commitTextInput();
            else if (capWin.mode === "screenshot") capWin.commitScreenshot(true, capWin.autoCopy);
            else if (capWin.mode === "record") capWin.commitRecord();
            else if (capWin.mode === "colorpicker" && capWin.hasSample) capWin.commitColorPick(false);
        }
        Keys.onTabPressed: event => {
            if (capWin.mode === "colorpicker") {
                capWin.cycleColorFormat();
                event.accepted = true;
            }
        }
        Keys.onPressed: event => {
            if (!capWin.textInputActive && capWin.mode === "screenshot" && (event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_C) {
                capWin.commitScreenshot(false, true);
                event.accepted = true;
                return;
            }
            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_Y) {
                capWin.redoAnnotation();
                event.accepted = true;
                return;
            }
            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_Z) {
                if (event.modifiers & Qt.ShiftModifier) capWin.redoAnnotation();
                else capWin.undoAnnotation();
                event.accepted = true;
                return;
            }
            if (capWin.mode === "colorpicker" && capWin.ready) {
                const step = (event.modifiers & Qt.ShiftModifier) ? 10 : 1;
                if (event.key === Qt.Key_Left) {
                    capWin.hasPointerPos = true;
                    capWin.updateLoupe(capWin.hoverX - step, capWin.hoverY);
                    event.accepted = true;
                } else if (event.key === Qt.Key_Right) {
                    capWin.hasPointerPos = true;
                    capWin.updateLoupe(capWin.hoverX + step, capWin.hoverY);
                    event.accepted = true;
                } else if (event.key === Qt.Key_Up) {
                    capWin.hasPointerPos = true;
                    capWin.updateLoupe(capWin.hoverX, capWin.hoverY - step);
                    event.accepted = true;
                } else if (event.key === Qt.Key_Down) {
                    capWin.hasPointerPos = true;
                    capWin.updateLoupe(capWin.hoverX, capWin.hoverY + step);
                    event.accepted = true;
                } else if (event.key === Qt.Key_Space) {
                    capWin.cycleColorFormat();
                    event.accepted = true;
                }
            }
        }

        NumberAnimation {
            id: fadeIn
            target: root
            property: "opacity"
            to: 1.0
            duration: Motion.fast
            easing.type: Easing.OutCubic
        }

        NumberAnimation {
            id: fadeOut
            target: root
            property: "opacity"
            to: 0.0
            duration: 120
            easing.type: Easing.InCubic
            onStopped: {
                Core.clearFrozenFrame();
                capWin.closedDone();
            }
        }

        // Frozen screenshot frame
        Image {
            id: frozenImg
            anchors.fill: parent
            visible: capWin.ready
            source: capWin.frozenUrl
            cache: false
            smooth: false
        }

        readonly property real scrimAlphaTarget: (capWin.ready && frozenImg.status === Image.Ready && capWin.mode !== "colorpicker") ? 0.46 : 0.0
        property real scrimAlpha: scrimAlphaTarget
        Behavior on scrimAlpha { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }

        // Live annotation canvas
        AnnotationCanvas {
            id: annoCanvas
            shot: capWin
            visible: capWin.ready && capWin.mode === "screenshot"
        }

        // Circular cutout scrim using a pure GPU Rectangle (no Canvas/FBO)
        Item {
            id: toolScrim
            anchors.fill: parent
            clip: true
            property bool animEnabled: true
            property real clearProgress: (!capWin.hasSelection && capWin.mode === "screenshot" && capWin.activeTool !== "select") ? 1.0 : 0.0
            Behavior on clearProgress {
                enabled: toolScrim.animEnabled
                NumberAnimation { duration: 300; easing.type: Easing.OutCubic }
            }
            visible: capWin.ready && capWin.mode !== "colorpicker" && !capWin.hasSelection && clearProgress < 0.999

            readonly property real maxR: Math.ceil(Math.hypot(width / 2, height / 2)) + 2
            readonly property real holeR: maxR * clearProgress

            Rectangle {
                anchors.centerIn: parent
                width: (toolScrim.holeR + toolScrim.maxR) * 2
                height: width
                radius: width / 2
                color: "transparent"
                border.width: toolScrim.maxR
                border.color: Qt.rgba(0, 0, 0, root.scrimAlpha)
            }
        }

        Item {
            visible: capWin.ready && capWin.mode !== "colorpicker" && capWin.hasSelection
            anchors.fill: parent

            Rectangle { x: 0; y: 0; width: parent.width; height: Math.max(0, capWin.visY); color: Qt.rgba(0, 0, 0, root.scrimAlpha) }
            Rectangle { x: 0; y: Math.max(0, capWin.visY) + Math.max(0, capWin.visH); width: parent.width; height: Math.max(0, parent.height - y); color: Qt.rgba(0, 0, 0, root.scrimAlpha) }
            Rectangle { x: 0; y: Math.max(0, capWin.visY); width: Math.max(0, capWin.visX); height: Math.max(0, capWin.visH); color: Qt.rgba(0, 0, 0, root.scrimAlpha) }
            Rectangle { x: Math.max(0, capWin.visX) + Math.max(0, capWin.visW); y: Math.max(0, capWin.visY); width: Math.max(0, parent.width - x); height: Math.max(0, capWin.visH); color: Qt.rgba(0, 0, 0, root.scrimAlpha) }

            Rectangle {
                x: Math.max(0, capWin.visX); y: Math.max(0, capWin.visY); width: Math.max(0, capWin.visW); height: Math.max(0, capWin.visH)
                color: "transparent"
                border.width: 2
                border.color: capWin.mode === "record" ? "#FF5C5C" : Theme.primary

                // Crisp corner handle dots
                Repeater {
                    model: [{ px: 0, py: 0 }, { px: 1, py: 0 }, { px: 0, py: 1 }, { px: 1, py: 1 }]
                    delegate: Rectangle {
                        required property var modelData
                        width: 10; height: 10; radius: 5
                        x: modelData.px * parent.width - 5
                        y: modelData.py * parent.height - 5
                        color: "#FFFFFF"
                        border.width: 2
                        border.color: capWin.mode === "record" ? "#FF5C5C" : Theme.primary
                    }
                }

                // Live W × H pill
                Rectangle {
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.topMargin: parent.y > 32 ? -28 : 8
                    anchors.leftMargin: parent.y > 32 ? 0 : 8
                    height: 22; width: dimTxt.implicitWidth + 14; radius: 11
                    color: Theme.glassSurfaceHigh
                    border.width: 1; border.color: Theme.glassBorder
                    Text {
                        id: dimTxt
                        anchors.centerIn: parent
                        text: Math.round(capWin.selW) + " × " + Math.round(capWin.selH)
                        color: Theme.fgSurface; font.family: Theme.fontMono; font.pixelSize: 10; font.weight: Font.DemiBold
                    }
                }
            }
        }

        // Window snapping hover guide (shrinks toward window contour)
        Rectangle {
            id: windowSnapGuide
            visible: capWin.ready && capWin.windowSnap && capWin.mode !== "colorpicker" && (capWin.mode === "record" || capWin.activeTool === "select") && !capWin.hasSelection && capWin.hoveredWindow !== null
            x: (capWin.hoveredWindow ? capWin.hoveredWindow.x : 0) - capWin.snapGuidePad
            y: (capWin.hoveredWindow ? capWin.hoveredWindow.y : 0) - capWin.snapGuidePad
            width: (capWin.hoveredWindow ? capWin.hoveredWindow.w : 0) + capWin.snapGuidePad * 2
            height: (capWin.hoveredWindow ? capWin.hoveredWindow.h : 0) + capWin.snapGuidePad * 2
            color: Qt.rgba(Theme.primary.r, Theme.primary.g, Theme.primary.b, 0.08)
            border.width: 2
            border.color: Qt.rgba(Theme.primary.r, Theme.primary.g, Theme.primary.b, 0.75)
            radius: 6
            opacity: visible ? 1.0 : 0.0
            Behavior on opacity { NumberAnimation { duration: 120 } }
        }

        // Main pointer handler (selection / annotations / eyedropper / colorpicker)
        MouseArea {
            id: mainMouse
            anchors.fill: parent
            hoverEnabled: true
            enabled: capWin.ready
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: Qt.CrossCursor

            property bool movingSelection: false
            property bool snappedOnPress: false
            property var pendingSnapWindow: null
            property bool cancelledByRightClick: false
            property real moveOffX: 0
            property real moveOffY: 0
            property real lastMouseX: 0
            property real lastMouseY: 0

            onExited: capWin.hoveredWindow = null

            onEntered: {
                root.forceActiveFocus();
                if (capWin.showLoupe && (mouseX > 0 || mouseY > 0)) {
                    capWin.hasPointerPos = true;
                    capWin.updateLoupe(mouseX, mouseY);
                }
            }

            onWheel: wheel => {
                if (capWin.mode === "colorpicker") {
                    capWin.cycleColorFormat();
                    wheel.accepted = true;
                }
            }

            onPressed: mouse => {
                capWin.hoverX = mouse.x;
                capWin.hoverY = mouse.y;
                lastMouseX = mouse.x;
                lastMouseY = mouse.y;
                if (capWin.colorPickerOpen) capWin.colorPickerOpen = false;
                if (capWin.delayPopupOpen) capWin.delayPopupOpen = false;
                if (capWin.textInputActive) { capWin.commitTextInput(); return; }

                if (capWin.mode === "colorpicker" || capWin.activeTool === "eyedrop") {
                    capWin.hasPointerPos = true;
                    capWin.updateLoupe(mouse.x, mouse.y);
                    const keepOpen = (mouse.button === Qt.RightButton) || Boolean(mouse.modifiers & Qt.ShiftModifier);
                    capWin.commitColorPick(keepOpen);
                    return;
                }

                if (mouse.button === Qt.RightButton) {
                    if (mouse.buttons & Qt.LeftButton) {
                        cancelledByRightClick = true;
                        if (capWin.currentStroke) {
                            capWin.currentStroke = null;
                            annoCanvas.requestPaint();
                        } else if (capWin.selecting || movingSelection || snappedOnPress) {
                            capWin.selecting = false;
                            movingSelection = false;
                            snappedOnPress = false;
                            pendingSnapWindow = null;
                            capWin.hasSelection = false;
                            capWin.selW = 0;
                            capWin.selH = 0;
                        }
                        return;
                    }
                    capWin.closeClean();
                    return;
                }

                if (mouse.button !== Qt.LeftButton) return;
                cancelledByRightClick = false;

                const t = capWin.mode === "record" ? "select" : capWin.activeTool;
                if (t === "select") {
                    if (capWin.hasSelection
                        && mouse.x >= capWin.selX && mouse.x <= capWin.selX + capWin.selW
                        && mouse.y >= capWin.selY && mouse.y <= capWin.selY + capWin.selH) {
                        movingSelection = true;
                        snappedOnPress = false;
                        moveOffX = mouse.x - capWin.selX;
                        moveOffY = mouse.y - capWin.selY;
                    } else if (!capWin.hasSelection && capWin.windowSnap && capWin.hoveredWindow) {
                        movingSelection = false;
                        snappedOnPress = true;
                        pendingSnapWindow = capWin.hoveredWindow;
                        capWin.startX = mouse.x;
                        capWin.startY = mouse.y;
                    } else {
                        movingSelection = false;
                        snappedOnPress = false;
                        capWin.springEnabled = false;
                        capWin.selecting = true;
                        capWin.hasSelection = true;
                        capWin.startX = mouse.x;
                        capWin.startY = mouse.y;
                        capWin.selX = mouse.x;
                        capWin.selY = mouse.y;
                        capWin.selW = 0;
                        capWin.selH = 0;
                        capWin.springEnabled = true;
                    }
                } else if (t === "eraser") {
                    capWin.eraseNear(mouse.x, mouse.y);
                } else if (t === "text") {
                    capWin.textInputX = mouse.x;
                    capWin.textInputY = mouse.y;
                    capWin.textInputActive = true;
                    Qt.callLater(() => inlineTextInput.forceActiveFocus());
                } else if (t === "number") {
                    const next = capWin.annotations.slice();
                    next.push({ tool: "number", color: capWin.activeColor, width: capWin.strokeWidth, radius: 14, x: mouse.x, y: mouse.y, num: capWin.nextStampNum++ });
                    capWin.annotations = next;
                    capWin.redoStack = [];
                    annoCanvas.requestPaint();
                } else if (t === "pen" || t === "highlighter") {
                    capWin.currentStroke = { tool: t, color: capWin.activeColor, width: t === "highlighter" ? capWin.strokeWidth * 3.2 : capWin.strokeWidth, points: [[mouse.x, mouse.y]] };
                    annoCanvas.requestPaint();
                } else {
                    capWin.shapeSpringEnabled = false;
                    capWin.visShapeX2 = mouse.x;
                    capWin.visShapeY2 = mouse.y;
                    capWin.shapeSpringEnabled = true;
                    capWin.currentStroke = { tool: t, color: capWin.activeColor, width: capWin.strokeWidth, x1: mouse.x, y1: mouse.y, x2: mouse.x, y2: mouse.y };
                    annoCanvas.requestPaint();
                }
            }

            onPositionChanged: mouse => {
                capWin.hoverX = mouse.x;
                capWin.hoverY = mouse.y;
                if (capWin.showLoupe) {
                    capWin.hasPointerPos = true;
                    capWin.updateLoupe(mouse.x, mouse.y);
                    return;
                }
                if (!pressed) {
                    capWin.updateHoveredWindow(mouse.x, mouse.y);
                    lastMouseX = mouse.x;
                    lastMouseY = mouse.y;
                    return;
                }
                if (cancelledByRightClick) {
                    lastMouseX = mouse.x;
                    lastMouseY = mouse.y;
                    return;
                }
                if (snappedOnPress) {
                    if (Math.hypot(mouse.x - capWin.startX, mouse.y - capWin.startY) <= 6) return;
                    snappedOnPress = false;
                    pendingSnapWindow = null;
                    capWin.hoveredWindow = null;
                    capWin.springEnabled = false;
                    capWin.selecting = true;
                    capWin.hasSelection = true;
                    capWin.selX = capWin.startX;
                    capWin.selY = capWin.startY;
                    capWin.selW = 0;
                    capWin.selH = 0;
                    capWin.springEnabled = true;
                }
                if (movingSelection) {
                    capWin.selX = Math.max(0, Math.min(root.width - capWin.selW, mouse.x - moveOffX));
                    capWin.selY = Math.max(0, Math.min(root.height - capWin.selH, mouse.y - moveOffY));
                    lastMouseX = mouse.x;
                    lastMouseY = mouse.y;
                    return;
                }
                if (capWin.selecting) {
                    const stepX = mouse.x - lastMouseX;
                    const stepY = mouse.y - lastMouseY;
                    lastMouseX = mouse.x;
                    lastMouseY = mouse.y;
                    const moveMod = capWin.moveKey === "ctrl"
                        ? ((mouse.modifiers & Qt.ControlModifier) !== 0)
                        : ((mouse.modifiers & Qt.ShiftModifier) !== 0);
                    if (moveMod) {
                        const newSelX = Math.max(0, Math.min(root.width - capWin.selW, capWin.selX + stepX));
                        const newSelY = Math.max(0, Math.min(root.height - capWin.selH, capWin.selY + stepY));
                        capWin.startX += (newSelX - capWin.selX);
                        capWin.startY += (newSelY - capWin.selY);
                        capWin.selX = newSelX;
                        capWin.selY = newSelY;
                        return;
                    }
                    const squareMod = capWin.moveKey === "ctrl"
                        ? ((mouse.modifiers & Qt.ShiftModifier) !== 0)
                        : ((mouse.modifiers & Qt.ControlModifier) !== 0);
                    let dx = mouse.x - capWin.startX;
                    let dy = mouse.y - capWin.startY;
                    if (squareMod) {
                        const side = Math.max(Math.abs(dx), Math.abs(dy));
                        dx = (dx < 0 ? -1 : 1) * side;
                        dy = (dy < 0 ? -1 : 1) * side;
                    }
                    capWin.selX = Math.min(capWin.startX, capWin.startX + dx);
                    capWin.selY = Math.min(capWin.startY, capWin.startY + dy);
                    capWin.selW = Math.abs(dx);
                    capWin.selH = Math.abs(dy);
                    return;
                }
                lastMouseX = mouse.x;
                lastMouseY = mouse.y;
                if (!(mouse.buttons & Qt.LeftButton)) return;
                if (capWin.activeTool === "eraser") {
                    capWin.eraseNear(mouse.x, mouse.y);
                } else if (capWin.currentStroke) {
                    if (capWin.currentStroke.points) {
                        capWin.currentStroke.points.push([mouse.x, mouse.y]);
                    } else {
                        capWin.currentStroke.x2 = mouse.x;
                        capWin.currentStroke.y2 = mouse.y;
                        capWin.visShapeX2 = mouse.x;
                        capWin.visShapeY2 = mouse.y;
                    }
                    annoCanvas.requestPaint();
                }
            }

            onReleased: mouse => {
                const snapWin = snappedOnPress ? pendingSnapWindow : null;
                snappedOnPress = false;
                pendingSnapWindow = null;
                if (cancelledByRightClick) {
                    if (!(mouse.buttons & Qt.LeftButton)) cancelledByRightClick = false;
                    return;
                }
                if (snapWin && (capWin.mode === "record" || capWin.activeTool === "select")) {
                    capWin.springEnabled = false;
                    capWin.selX = snapWin.x;
                    capWin.selY = snapWin.y;
                    capWin.selW = snapWin.w;
                    capWin.selH = snapWin.h;
                    capWin.hasSelection = true;
                    capWin.hoveredWindow = null;
                    capWin.springEnabled = true;
                    if (capWin.mode === "screenshot" && capWin.instantShot) {
                        capWin.commitScreenshot(true, capWin.autoCopy);
                    }
                    return;
                }
                if (movingSelection) {
                    movingSelection = false;
                    return;
                }
                if (capWin.selecting) {
                    capWin.selecting = false;
                    if (capWin.selW < 4 || capWin.selH < 4) {
                        capWin.hasSelection = false;
                    } else if (capWin.mode === "screenshot" && capWin.instantShot) {
                        capWin.commitScreenshot(true, capWin.autoCopy);
                        return;
                    }
                }
                if (capWin.currentStroke) {
                    const next = capWin.annotations.slice();
                    next.push(capWin.currentStroke);
                    capWin.annotations = next;
                    capWin.redoStack = [];
                    capWin.currentStroke = null;
                    annoCanvas.requestPaint();
                }
            }
        }

        // Inline text annotation input
        Rectangle {
            visible: capWin.textInputActive
            x: capWin.textInputX
            y: capWin.textInputY
            width: Math.max(120, inlineTextInput.implicitWidth + 16)
            height: 32
            radius: 8
            color: Theme.glassSurfaceHigh
            border.width: 1.5
            border.color: capWin.activeColor
            TextInput {
                id: inlineTextInput
                anchors.fill: parent
                anchors.leftMargin: 8; anchors.rightMargin: 8
                verticalAlignment: TextInput.AlignVCenter
                color: capWin.activeColor
                font.family: Theme.fontSans
                font.pixelSize: 16
                font.bold: true
                onAccepted: capWin.commitTextInput()
            }
        }

        // Teardrop 9×9 Pixel Loupe (Color Picker & Screenshot Eyedropper)
        TeardropLoupe {
            id: teardropLoupe
            shot: capWin
            suppressed: capWin.mode === "colorpicker" && colorPickerDock.dockHovered
            displayText: capWin.mode === "colorpicker" ? capWin.currentFormatted() : capWin.pickedHex
        }

        // Bottom floating Color Picker dock (HEX / RGB / HSL + recent swatches + hints)
        ColorPickerDock {
            id: colorPickerDock
            shot: capWin
            visible: capWin.ready && capWin.mode === "colorpicker"
            transform: Translate {
                y: colorPickerDock.visible ? 0 : 28
                Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            }
        }

        // Top Annotation Toolbar (slides down smoothly)
        AnnotationToolbar {
            id: annoToolbar
            shot: capWin
            visible: capWin.ready && capWin.mode === "screenshot"
            opacity: visible ? 1.0 : 0.0
            transform: Translate {
                y: annoToolbar.visible ? 0 : -24
                Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            }
            Behavior on opacity { NumberAnimation { duration: 150 } }
        }

        // Color picker popover anchored beneath top annotation toolbar
        ColorPickerPopover {
            shot: capWin
            anchors.top: annoToolbar.bottom
            anchors.horizontalCenter: parent.horizontalCenter
        }

        // Delay / Retake popup anchored above the bottom action toolbar
        DelayRetakePopup {
            shot: capWin
            anchors.bottom: bottomBar.top
            anchors.horizontalCenter: bottomBar.horizontalCenter
            z: 20
        }

        // Bottom Action Toolbar (slides up smoothly)
        ScreenshotActionToolbar {
            id: bottomBar
            shot: capWin
            visible: capWin.ready && capWin.mode !== "colorpicker"
            transform: Translate {
                y: bottomBar.visible ? 0 : 28
                Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            }
        }

        // Error pill if native screencopy failed
        Rectangle {
            visible: capWin.errorState
            anchors.centerIn: parent
            height: 54; width: errRow.implicitWidth + 32; radius: 18
            color: Theme.glassSurfaceHigh
            border.width: 1; border.color: Theme.alpha(Theme.error, 0.5)
            RowLayout {
                id: errRow
                anchors.centerIn: parent
                spacing: 12
                Text { text: "Capture failed — compositor may not support wlr-screencopy."; color: Theme.error; font.family: Theme.fontSans; font.pixelSize: 12; font.weight: Font.Medium }
                Rectangle {
                    height: 30; width: 64; radius: 15; color: Theme.surfaceContainerHighest
                    Text { anchors.centerIn: parent; text: "Close"; color: Theme.fgSurface; font.family: Theme.fontSans; font.pixelSize: 11; font.weight: Font.DemiBold }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: capWin.closeClean() }
                }
            }
        }
    }
}
