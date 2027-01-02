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
    property var session: null
    property real screenX: 0
    property real screenY: 0
    property bool isPrimaryCapture: true
    readonly property real offX: session ? (screenX - session.virtualX) : 0
    readonly property real offY: session ? (screenY - session.virtualY) : 0
    readonly property real virtualW: session ? session.virtualW : Math.max(1, root.width)
    readonly property real virtualH: session ? session.virtualH : Math.max(1, root.height)
    readonly property string safeScreenName: {
        const n = String(targetScreenName || "").replace(/[^A-Za-z0-9_-]/g, "_");
        return n.length > 0 ? n : "default";
    }
    readonly property bool isToolbarHost: {
        if (!session) return true;
        if (hasSelection && selW >= 4 && selH >= 4) {
            const cx = selX + selW * 0.5;
            const cy = selY + selH * 0.5;
            const inThis = cx >= offX && cx < (offX + root.width) && cy >= offY && cy < (offY + root.height);
            if (inThis) return true;
            // Fallback to primary if center falls in a gap between mismatched monitors
            const anyMatch = false;
            return isPrimaryCapture && (cx < 0 || cy < 0 || cx >= virtualW || cy >= virtualH);
        }
        if (session.activeScreenName && session.activeScreenName.length > 0) {
            return session.activeScreenName === targetScreenName;
        }
        return isPrimaryCapture;
    }
    readonly property string colorFormat: String((Core.config && Core.config.colorPickerFormat) || "hex")
    readonly property var recentColors: (Core.config && Core.config.recentColors) || []
    signal closedDone()
    signal retakeRequested(int delayMs)

    readonly property string tmpPath: "/tmp/expressive-capture-frame-" + safeScreenName + ".png"
    readonly property var cfg: Core.config || ({})
    readonly property string saveDir: String(cfg.screenshotDir || "~/Pictures/Screenshots")
    readonly property string saveFmt: String(cfg.screenshotFormat || "png")
    readonly property bool autoCopy: Boolean(cfg.screenshotCopyClipboard !== undefined ? cfg.screenshotCopyClipboard : true)
    readonly property bool instantShot: Boolean(cfg.screenshotInstant)
    readonly property bool windowSnap: cfg.screenshotWindowSnap !== undefined ? Boolean(cfg.screenshotWindowSnap) : true
    readonly property int delaySec: Number(cfg.screenshotDelaySec || 0)
    readonly property string moveKey: String(cfg.screenshotMoveKey || "shift")
    readonly property bool stickyCornersEnabled: cfg.screenshotStickyCorners !== undefined ? Boolean(cfg.screenshotStickyCorners) : true
    readonly property int stickyCornerMarginPx: cfg.screenshotStickyCornerMargin !== undefined ? Number(cfg.screenshotStickyCornerMargin) : 8
    readonly property bool showCrosshairCfg: cfg.screenshotShowCrosshair !== undefined ? Boolean(cfg.screenshotShowCrosshair) : true
    readonly property bool showScreenshotLoupeCfg: cfg.screenshotShowLoupe !== undefined ? Boolean(cfg.screenshotShowLoupe) : true

    readonly property bool ready: session ? Boolean(session.ready) : false
    readonly property bool errorState: session ? Boolean(session.errorState) : false
    readonly property string frozenUrl: (session && session.ready)
        ? ("file://" + tmpPath + "?s=" + session.freezeSeq)
        : ""

    // One-shot toolbar retake delay state
    property bool delayPopupOpen: false
    property real retakeDelay: delaySec > 0 ? delaySec : 3.0

    // Global virtual-desktop selection rect (shared across all monitor overlays)
    readonly property bool selecting: session ? session.selecting : false
    readonly property bool hasSelection: session ? session.hasSelection : false
    readonly property real startX: session ? session.startX : 0
    readonly property real startY: session ? session.startY : 0
    readonly property real selX: session ? session.selX : 0
    readonly property real selY: session ? session.selY : 0
    readonly property real selW: session ? session.selW : 0
    readonly property real selH: session ? session.selH : 0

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

        const gx = mx + offX;
        const gy = my + offY;
        const vx = session ? session.virtualX : 0;
        const vy = session ? session.virtualY : 0;
        for (let i = 0; i < wins.length; i++) {
            const w = wins[i];
            if (!w || !w.visible || w.minimized || w.tab_hidden) continue;
            if (!w.w || !w.h) continue;
            const lx = Math.max(0, Number(w.x || 0) - vx);
            const ly = Math.max(0, Number(w.y || 0) - vy);
            const rx = Math.min(virtualW, Number(w.x || 0) - vx + Number(w.w));
            const by = Math.min(virtualH, Number(w.y || 0) - vy + Number(w.h));
            const lw = rx - lx;
            const lh = by - ly;
            if (lw < 4 || lh < 4) continue;
            if (gx >= lx && gx <= rx && gy >= ly && gy <= by) {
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

    // Expressive jiggly spring-smoothed visual coordinates in THIS monitor's local space
    readonly property bool springEnabled: session ? session.springEnabled : true
    property real visX: selX - offX
    property real visY: selY - offY
    property real visW: selW
    property real visH: selH
    readonly property real clipX1: Math.max(0, Math.min(root.width, visX))
    readonly property real clipY1: Math.max(0, Math.min(root.height, visY))
    readonly property real clipX2: Math.max(0, Math.min(root.width, visX + visW))
    readonly property real clipY2: Math.max(0, Math.min(root.height, visY + visH))
    readonly property bool selIntersectsScreen: (clipX2 > clipX1) && (clipY2 > clipY1)

    Behavior on visX { enabled: capWin.springEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
    Behavior on visY { enabled: capWin.springEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
    Behavior on visW { enabled: capWin.springEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }
    Behavior on visH { enabled: capWin.springEnabled; SpringAnimation { spring: 10.8; damping: 0.37; epsilon: 0.45 } }

    // Shared annotation state (proxied to session so edits span monitors cleanly)
    property string activeTool: session ? session.activeTool : "select"
    onActiveToolChanged: if (session && session.activeTool !== activeTool) session.activeTool = activeTool
    property string prevToolBeforeEyedrop: session ? session.prevToolBeforeEyedrop : "pen"
    onPrevToolBeforeEyedropChanged: if (session && session.prevToolBeforeEyedrop !== prevToolBeforeEyedrop) session.prevToolBeforeEyedrop = prevToolBeforeEyedrop
    property string activeColor: session ? session.activeColor : "#FF4D4F"
    onActiveColorChanged: if (session && session.activeColor !== activeColor) session.activeColor = activeColor
    property real strokeWidth: session ? session.strokeWidth : 4
    onStrokeWidthChanged: if (session && session.strokeWidth !== strokeWidth) session.strokeWidth = strokeWidth
    property bool colorPickerOpen: false
    readonly property var annotations: session ? session.annotations : []
    readonly property var redoStack: session ? session.redoStack : []
    readonly property var currentStroke: session ? session.currentStroke : null
    readonly property real visShapeX2: session ? session.visShapeX2 : 0
    readonly property real visShapeY2: session ? session.visShapeY2 : 0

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
    readonly property bool isActiveScreen: !session || !session.activeScreenName || session.activeScreenName === targetScreenName
    readonly property bool showLoupe: ready && (
        mode === "colorpicker"
        || activeTool === "eyedrop"
        || (showScreenshotLoupeCfg && mode === "screenshot" && activeTool === "select" && isActiveScreen && hasPointerPos && !textInputActive && !delayPopupOpen && !colorPickerOpen)
    )
    readonly property bool showCrosshair: ready && showCrosshairCfg && mode !== "colorpicker"
        && (mode === "record" || activeTool === "select")
        && isActiveScreen && hasPointerPos && !textInputActive && !delayPopupOpen && !colorPickerOpen
        && !mainMouse.movingSelection
    readonly property bool bottomBarNear: hasSelection && selIntersectsScreen && (clipY2 > root.height - 96)

    function snapMonitorCoord(localVal, limit) {
        if (localVal <= 1.0) return 0;
        if (localVal >= limit - 1.5) return limit;
        return Math.round(localVal);
    }

    layerVisible: true
    anchorTop: true
    anchorBottom: true
    anchorLeft: true
    anchorRight: true
    exclusiveZone: -1
    layer: "overlay"
    keyboardFocus: isPrimaryCapture ? "exclusive" : "ondemand"
    scope: "expressive-capture"
    stickyCorners: capWin.stickyCornersEnabled
    stickyCornerMargin: capWin.stickyCornerMarginPx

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
        const info = Core.samplePixelInfo(Math.round(cx + offX), Math.round(cy + offY), Math.round(virtualW), Math.round(virtualH), 4);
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

    function bumpAnno() {
        if (session) session.annoTick = session.annoTick + 1;
        else annoCanvas.requestPaint();
    }

    function undoAnnotation() {
        if (!session || session.annotations.length === 0) return;
        const copy = session.annotations.slice();
        const popped = copy.pop();
        session.annotations = copy;
        const rcopy = session.redoStack.slice();
        rcopy.push(popped);
        session.redoStack = rcopy;
        bumpAnno();
    }

    function redoAnnotation() {
        if (!session || session.redoStack.length === 0) return;
        const rcopy = session.redoStack.slice();
        const popped = rcopy.pop();
        session.redoStack = rcopy;
        const copy = session.annotations.slice();
        copy.push(popped);
        session.annotations = copy;
        bumpAnno();
    }

    function eraseNear(gx, gy) {
        if (!session) return;
        const thresh = 20;
        const next = [];
        const removed = [];
        for (let i = 0; i < session.annotations.length; i++) {
            const s = session.annotations[i];
            let hit = false;
            if (s.points) {
                for (let j = 0; j < s.points.length; j++) {
                    if (Math.hypot(s.points[j][0] - gx, s.points[j][1] - gy) < thresh) { hit = true; break; }
                }
            } else if (s.x !== undefined && s.y !== undefined) {
                hit = Math.hypot(s.x - gx, s.y - gy) < thresh + 10;
            } else {
                const mx = (s.x1 + s.x2) / 2;
                const my = (s.y1 + s.y2) / 2;
                hit = Math.hypot(mx - gx, my - gy) < thresh + 12
                    || Math.hypot(s.x1 - gx, s.y1 - gy) < thresh
                    || Math.hypot(s.x2 - gx, s.y2 - gy) < thresh;
            }
            if (hit) removed.push(s);
            else next.push(s);
        }
        if (removed.length > 0) {
            session.annotations = next;
            session.redoStack = session.redoStack.concat(removed);
            bumpAnno();
        }
    }

    function commitTextInput() {
        const t = inlineTextInput.text.trim();
        if (t.length > 0 && session) {
            const next = session.annotations.slice();
            next.push({
                tool: "text",
                color: activeColor,
                width: strokeWidth,
                size: strokeWidth <= 3 ? 18 : (strokeWidth <= 6 ? 24 : 32),
                x: textInputX + offX,
                y: textInputY + offY,
                text: t
            });
            session.annotations = next;
            session.redoStack = [];
            bumpAnno();
        }
        inlineTextInput.text = "";
        textInputActive = false;
        root.forceActiveFocus();
    }

    function closeClean() {
        delayPopupOpen = false;
        if (mode === "colorpicker" && root.opacity > 0.05 && !fadeOut.running) {
            fadeOut.restart();
            return;
        }
        closedDone();
    }

    function retakeWithDelay(secs) {
        delayPopupOpen = false;
        colorPickerOpen = false;
        if (textInputActive) commitTextInput();
        const ms = Math.max(80, Math.round(Math.max(0, secs) * 1000));
        retakeRequested(ms);
    }

    function onFreezeUpdated() {
        if (ready) {
            updateLoupe(root.width / 2, root.height / 2);
            if (mode === "colorpicker") {
                root.opacity = 0.0;
                fadeIn.restart();
            }
            if (isPrimaryCapture) root.forceActiveFocus();
        }
    }

    function selectFullScreen() {
        if (!session) return;
        session.selX = offX;
        session.selY = offY;
        session.selW = root.width;
        session.selH = root.height;
        session.hasSelection = true;
    }

    function triggerFullScreen() {
        if (!session) return;
        selectFullScreen();
        if (mode === "screenshot" && instantShot) {
            commitScreenshot(true, autoCopy);
        } else if (mode === "record") {
            commitRecord();
        }
    }

    function commitScreenshot(doSave, doCopy) {
        if (textInputActive) commitTextInput();
        if (!hasSelection || selW < 2 || selH < 2) selectFullScreen();
        const saved = Core.saveCapturedRegion(
            Math.round(selX),
            Math.round(selY),
            Math.round(selW),
            Math.round(selH),
            Math.round(virtualW),
            Math.round(virtualH),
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
        let targetOut = capWin.targetScreenName || (capWin.screen ? capWin.screen.name : "");
        let localX = 0;
        let localY = 0;
        let gw = 0;
        let gh = 0;
        if (hasSelection && selW >= 4 && selH >= 4) {
            const vx = session ? session.virtualX : 0;
            const vy = session ? session.virtualY : 0;
            const gx = Math.round(selX + vx);
            const gy = Math.round(selY + vy);
            gw = Math.max(2, Math.round(selW) & ~1);
            gh = Math.max(2, Math.round(selH) & ~1);
            geom = gx + "," + gy + " " + gw + "x" + gh;

            // Find the monitor containing the center of the selected region
            const cx = gx + gw / 2;
            const cy = gy + gh / 2;
            const screens = Qt.application.screens || [];
            let chosen = null;
            for (let i = 0; i < screens.length; i++) {
                const s = screens[i];
                if (!s) continue;
                if (cx >= s.virtualX && cx < s.virtualX + s.width
                    && cy >= s.virtualY && cy < s.virtualY + s.height) {
                    chosen = s;
                    break;
                }
            }
            if (chosen) {
                targetOut = chosen.name;
                localX = gx - chosen.virtualX;
                localY = gy - chosen.virtualY;
            } else {
                localX = gx - capWin.screenX;
                localY = gy - capWin.screenY;
            }
        }
        // Hide & destroy capture overlay immediately so zero scrim/border frames leak into video
        closeClean();
        Core.dispatch("capture.startRecord", {
            geometry: geom,
            dir: saveDir,
            output: targetOut,
            localX: localX,
            localY: localY,
            width: gw,
            height: gh
        });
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

    Component.onCompleted: {
        if (ready) onFreezeUpdated();
    }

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
            } else if (!capWin.textInputActive && capWin.ready && capWin.hasSelection && (capWin.mode === "screenshot" || capWin.mode === "record") && capWin.session) {
                const step = (event.modifiers & Qt.ShiftModifier) ? 10 : 1;
                const resizeMode = (event.modifiers & Qt.AltModifier) !== 0;
                if (event.key === Qt.Key_Left) {
                    if (resizeMode) capWin.session.selW = Math.max(2, capWin.selW - step);
                    else capWin.session.selX = Math.max(0, capWin.selX - step);
                    event.accepted = true;
                } else if (event.key === Qt.Key_Right) {
                    if (resizeMode) capWin.session.selW = Math.min(capWin.virtualW - capWin.selX, capWin.selW + step);
                    else capWin.session.selX = Math.min(capWin.virtualW - capWin.selW, capWin.selX + step);
                    event.accepted = true;
                } else if (event.key === Qt.Key_Up) {
                    if (resizeMode) capWin.session.selH = Math.max(2, capWin.selH - step);
                    else capWin.session.selY = Math.max(0, capWin.selY - step);
                    event.accepted = true;
                } else if (event.key === Qt.Key_Down) {
                    if (resizeMode) capWin.session.selH = Math.min(capWin.virtualH - capWin.selY, capWin.selH + step);
                    else capWin.session.selY = Math.min(capWin.virtualH - capWin.selH, capWin.selY + step);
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

        // Frozen screenshot frame (disabled in live record mode)
        Image {
            id: frozenImg
            anchors.fill: parent
            visible: capWin.ready && capWin.mode !== "record"
            source: capWin.mode === "record" ? "" : capWin.frozenUrl
            cache: false
            smooth: false
        }

        readonly property real scrimAlphaTarget: (capWin.ready && capWin.mode !== "colorpicker" && (capWin.mode === "record" || frozenImg.status === Image.Ready)) ? 0.46 : 0.0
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
            clip: true

            // Full scrim when selection is entirely on another monitor
            Rectangle {
                anchors.fill: parent
                visible: !capWin.selIntersectsScreen
                color: Qt.rgba(0, 0, 0, root.scrimAlpha)
            }

            Rectangle { visible: capWin.selIntersectsScreen; x: 0; y: 0; width: parent.width; height: capWin.clipY1; color: Qt.rgba(0, 0, 0, root.scrimAlpha) }
            Rectangle { visible: capWin.selIntersectsScreen; x: 0; y: capWin.clipY2; width: parent.width; height: Math.max(0, parent.height - capWin.clipY2); color: Qt.rgba(0, 0, 0, root.scrimAlpha) }
            Rectangle { visible: capWin.selIntersectsScreen; x: 0; y: capWin.clipY1; width: capWin.clipX1; height: Math.max(0, capWin.clipY2 - capWin.clipY1); color: Qt.rgba(0, 0, 0, root.scrimAlpha) }
            Rectangle { visible: capWin.selIntersectsScreen; x: capWin.clipX2; y: capWin.clipY1; width: Math.max(0, parent.width - capWin.clipX2); height: Math.max(0, capWin.clipY2 - capWin.clipY1); color: Qt.rgba(0, 0, 0, root.scrimAlpha) }

            Rectangle {
                visible: capWin.selIntersectsScreen
                x: capWin.visX; y: capWin.visY; width: Math.max(0, capWin.visW); height: Math.max(0, capWin.visH)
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
            x: (capWin.hoveredWindow ? (capWin.hoveredWindow.x - capWin.offX) : 0) - capWin.snapGuidePad
            y: (capWin.hoveredWindow ? (capWin.hoveredWindow.y - capWin.offY) : 0) - capWin.snapGuidePad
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

            onExited: {
                capWin.hoveredWindow = null;
                capWin.hasPointerPos = false;
            }

            onEntered: {
                if (capWin.session && capWin.targetScreenName.length > 0) {
                    capWin.session.activeScreenName = capWin.targetScreenName;
                }
                root.forceActiveFocus();
                capWin.hasPointerPos = true;
                capWin.hoverX = capWin.snapMonitorCoord(mouseX, root.width);
                capWin.hoverY = capWin.snapMonitorCoord(mouseY, root.height);
                if (capWin.showLoupe && capWin.mode !== "record") {
                    capWin.updateLoupe(Math.min(Math.max(0, root.width - 1), capWin.hoverX), Math.min(Math.max(0, root.height - 1), capWin.hoverY));
                }
            }

            onWheel: wheel => {
                if (capWin.mode === "colorpicker") {
                    capWin.cycleColorFormat();
                    wheel.accepted = true;
                }
            }

            onPressed: mouse => {
                if (!capWin.session) return;
                const sx = capWin.snapMonitorCoord(mouse.x, root.width);
                const sy = capWin.snapMonitorCoord(mouse.y, root.height);
                const gx = sx + capWin.offX;
                const gy = sy + capWin.offY;
                capWin.hoverX = Math.min(Math.max(0, root.width - 1), sx);
                capWin.hoverY = Math.min(Math.max(0, root.height - 1), sy);
                lastMouseX = gx;
                lastMouseY = gy;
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
                        if (capWin.session.currentStroke) {
                            capWin.session.currentStroke = null;
                            capWin.bumpAnno();
                        } else if (capWin.selecting || movingSelection || snappedOnPress) {
                            capWin.session.selecting = false;
                            movingSelection = false;
                            snappedOnPress = false;
                            pendingSnapWindow = null;
                            capWin.session.hasSelection = false;
                            capWin.session.selW = 0;
                            capWin.session.selH = 0;
                        }
                        return;
                    }
                    if (capWin.hasSelection) {
                        capWin.session.selecting = false;
                        capWin.session.hasSelection = false;
                        capWin.session.selW = 0;
                        capWin.session.selH = 0;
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
                        && gx >= capWin.selX && gx <= capWin.selX + capWin.selW
                        && gy >= capWin.selY && gy <= capWin.selY + capWin.selH) {
                        movingSelection = true;
                        snappedOnPress = false;
                        moveOffX = gx - capWin.selX;
                        moveOffY = gy - capWin.selY;
                    } else if (!capWin.hasSelection && capWin.windowSnap && capWin.hoveredWindow) {
                        movingSelection = false;
                        snappedOnPress = true;
                        pendingSnapWindow = capWin.hoveredWindow;
                        capWin.session.startX = gx;
                        capWin.session.startY = gy;
                    } else {
                        movingSelection = false;
                        snappedOnPress = false;
                        capWin.session.springEnabled = false;
                        capWin.session.selecting = true;
                        capWin.session.hasSelection = true;
                        capWin.session.startX = gx;
                        capWin.session.startY = gy;
                        capWin.session.selX = gx;
                        capWin.session.selY = gy;
                        capWin.session.selW = 0;
                        capWin.session.selH = 0;
                        capWin.session.springEnabled = true;
                    }
                } else if (t === "eraser") {
                    capWin.eraseNear(gx, gy);
                } else if (t === "text") {
                    capWin.textInputX = mouse.x;
                    capWin.textInputY = mouse.y;
                    capWin.textInputActive = true;
                    Qt.callLater(() => inlineTextInput.forceActiveFocus());
                } else if (t === "number") {
                    const next = capWin.session.annotations.slice();
                    next.push({ tool: "number", color: capWin.activeColor, width: capWin.strokeWidth, radius: 14, x: gx, y: gy, num: capWin.session.nextStampNum++ });
                    capWin.session.annotations = next;
                    capWin.session.redoStack = [];
                    capWin.bumpAnno();
                } else if (t === "pen" || t === "highlighter") {
                    capWin.session.currentStroke = { tool: t, color: capWin.activeColor, width: t === "highlighter" ? capWin.strokeWidth * 3.2 : capWin.strokeWidth, points: [[gx, gy]] };
                    capWin.bumpAnno();
                } else {
                    capWin.session.visShapeX2 = gx;
                    capWin.session.visShapeY2 = gy;
                    capWin.session.currentStroke = { tool: t, color: capWin.activeColor, width: capWin.strokeWidth, x1: gx, y1: gy, x2: gx, y2: gy };
                    capWin.bumpAnno();
                }
            }

            onPositionChanged: mouse => {
                if (!capWin.session) return;
                const sx = capWin.snapMonitorCoord(mouse.x, root.width);
                const sy = capWin.snapMonitorCoord(mouse.y, root.height);
                const gx = Math.max(0, Math.min(capWin.virtualW, sx + capWin.offX));
                const gy = Math.max(0, Math.min(capWin.virtualH, sy + capWin.offY));
                capWin.hasPointerPos = true;
                capWin.hoverX = Math.min(Math.max(0, root.width - 1), sx);
                capWin.hoverY = Math.min(Math.max(0, root.height - 1), sy);
                if (capWin.mode === "colorpicker" || capWin.activeTool === "eyedrop") {
                    capWin.updateLoupe(capWin.hoverX, capWin.hoverY);
                    return;
                }
                if (capWin.showLoupe && capWin.mode !== "record") {
                    capWin.updateLoupe(capWin.hoverX, capWin.hoverY);
                }
                if (!pressed) {
                    capWin.updateHoveredWindow(sx, sy);
                    lastMouseX = gx;
                    lastMouseY = gy;
                    return;
                }
                if (cancelledByRightClick) {
                    lastMouseX = gx;
                    lastMouseY = gy;
                    return;
                }
                if (snappedOnPress) {
                    if (Math.hypot(gx - capWin.startX, gy - capWin.startY) <= 6) return;
                    snappedOnPress = false;
                    pendingSnapWindow = null;
                    capWin.hoveredWindow = null;
                    capWin.session.springEnabled = false;
                    capWin.session.selecting = true;
                    capWin.session.hasSelection = true;
                    capWin.session.selX = capWin.startX;
                    capWin.session.selY = capWin.startY;
                    capWin.session.selW = 0;
                    capWin.session.selH = 0;
                    capWin.session.springEnabled = true;
                }
                if (movingSelection) {
                    capWin.session.selX = Math.max(0, Math.min(capWin.virtualW - capWin.selW, gx - moveOffX));
                    capWin.session.selY = Math.max(0, Math.min(capWin.virtualH - capWin.selH, gy - moveOffY));
                    lastMouseX = gx;
                    lastMouseY = gy;
                    return;
                }
                if (capWin.selecting) {
                    const stepX = gx - lastMouseX;
                    const stepY = gy - lastMouseY;
                    lastMouseX = gx;
                    lastMouseY = gy;
                    const moveMod = capWin.moveKey === "ctrl"
                        ? ((mouse.modifiers & Qt.ControlModifier) !== 0)
                        : ((mouse.modifiers & Qt.ShiftModifier) !== 0);
                    if (moveMod) {
                        const newSelX = Math.max(0, Math.min(capWin.virtualW - capWin.selW, capWin.selX + stepX));
                        const newSelY = Math.max(0, Math.min(capWin.virtualH - capWin.selH, capWin.selY + stepY));
                        capWin.session.startX += (newSelX - capWin.selX);
                        capWin.session.startY += (newSelY - capWin.selY);
                        capWin.session.selX = newSelX;
                        capWin.session.selY = newSelY;
                        return;
                    }
                    const squareMod = capWin.moveKey === "ctrl"
                        ? ((mouse.modifiers & Qt.ShiftModifier) !== 0)
                        : ((mouse.modifiers & Qt.ControlModifier) !== 0);
                    let dx = gx - capWin.startX;
                    let dy = gy - capWin.startY;
                    if (squareMod) {
                        const side = Math.max(Math.abs(dx), Math.abs(dy));
                        dx = (dx < 0 ? -1 : 1) * side;
                        dy = (dy < 0 ? -1 : 1) * side;
                    }
                    capWin.session.selX = Math.min(capWin.startX, capWin.startX + dx);
                    capWin.session.selY = Math.min(capWin.startY, capWin.startY + dy);
                    capWin.session.selW = Math.abs(dx);
                    capWin.session.selH = Math.abs(dy);
                    return;
                }
                lastMouseX = gx;
                lastMouseY = gy;
                if (!(mouse.buttons & Qt.LeftButton)) return;
                if (capWin.activeTool === "eraser") {
                    capWin.eraseNear(gx, gy);
                } else if (capWin.session.currentStroke) {
                    if (capWin.session.currentStroke.points) {
                        capWin.session.currentStroke.points.push([gx, gy]);
                    } else {
                        capWin.session.currentStroke.x2 = gx;
                        capWin.session.currentStroke.y2 = gy;
                        capWin.session.visShapeX2 = gx;
                        capWin.session.visShapeY2 = gy;
                    }
                    capWin.bumpAnno();
                }
            }

            onReleased: mouse => {
                if (!capWin.session) return;
                const snapWin = snappedOnPress ? pendingSnapWindow : null;
                snappedOnPress = false;
                pendingSnapWindow = null;
                if (cancelledByRightClick) {
                    if (!(mouse.buttons & Qt.LeftButton)) cancelledByRightClick = false;
                    return;
                }
                if (snapWin && (capWin.mode === "record" || capWin.activeTool === "select")) {
                    capWin.session.springEnabled = false;
                    capWin.session.selX = snapWin.x;
                    capWin.session.selY = snapWin.y;
                    capWin.session.selW = snapWin.w;
                    capWin.session.selH = snapWin.h;
                    capWin.session.hasSelection = true;
                    capWin.hoveredWindow = null;
                    capWin.session.springEnabled = true;
                    if (capWin.mode === "screenshot" && capWin.instantShot) {
                        capWin.commitScreenshot(true, capWin.autoCopy);
                    } else if (capWin.mode === "record") {
                        capWin.commitRecord();
                    }
                    return;
                }
                if (movingSelection) {
                    movingSelection = false;
                    return;
                }
                if (capWin.selecting) {
                    capWin.session.selecting = false;
                    if (capWin.selW < 4 || capWin.selH < 4) {
                        capWin.session.hasSelection = false;
                    } else if (capWin.mode === "screenshot" && capWin.instantShot) {
                        capWin.commitScreenshot(true, capWin.autoCopy);
                        return;
                    } else if (capWin.mode === "record") {
                        capWin.commitRecord();
                        return;
                    }
                }
                if (capWin.session.currentStroke) {
                    const next = capWin.session.annotations.slice();
                    next.push(capWin.session.currentStroke);
                    capWin.session.annotations = next;
                    capWin.session.redoStack = [];
                    capWin.session.currentStroke = null;
                    capWin.bumpAnno();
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

        // ShareX-style full-screen crosshair guides + coordinate badge
        Item {
            id: crosshairLayer
            anchors.fill: parent
            visible: capWin.showCrosshair
            z: 5

            readonly property real cx: Math.max(0, Math.min(parent.width - 1, Math.round(capWin.hoverX)))
            readonly property real cy: Math.max(0, Math.min(parent.height - 1, Math.round(capWin.hoverY)))

            // Horizontal contrast halo + line
            Rectangle { x: 0; y: crosshairLayer.cy - 1; width: parent.width; height: 3; color: Qt.rgba(0, 0, 0, 0.35) }
            Rectangle { x: 0; y: crosshairLayer.cy; width: parent.width; height: 1; color: Qt.rgba(1, 1, 1, 0.82) }
            // Vertical contrast halo + line
            Rectangle { x: crosshairLayer.cx - 1; y: 0; width: 3; height: parent.height; color: Qt.rgba(0, 0, 0, 0.35) }
            Rectangle { x: crosshairLayer.cx; y: 0; width: 1; height: parent.height; color: Qt.rgba(1, 1, 1, 0.82) }

            // Compact cursor coordinate pill when loupe isn't already showing coords
            Rectangle {
                visible: !teardropLoupe.shouldShow
                x: Math.min(parent.width - width - 10, crosshairLayer.cx + 14)
                y: crosshairLayer.cy + 14 + height > parent.height - 10
                    ? (crosshairLayer.cy - height - 14)
                    : (crosshairLayer.cy + 14)
                height: 20
                width: coordTxt.implicitWidth + 12
                radius: 6
                color: Qt.rgba(0.06, 0.07, 0.1, 0.82)
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.18)

                Text {
                    id: coordTxt
                    anchors.centerIn: parent
                    text: capWin.selecting
                        ? (Math.round(capWin.selW) + " × " + Math.round(capWin.selH))
                        : (Math.round(capWin.hoverX + capWin.offX) + ", " + Math.round(capWin.hoverY + capWin.offY))
                    color: "#FFFFFF"
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
            }
        }

        // Teardrop 9×9 Pixel Loupe (Color Picker, Eyedropper & Screenshot Precision Select)
        TeardropLoupe {
            id: teardropLoupe
            shot: capWin
            z: 6
            suppressed: (capWin.mode === "colorpicker" && colorPickerDock.dockHovered)
                || (capWin.mode === "screenshot" && capWin.activeTool === "select" && (annoToolbar.hovered || bottomBar.hovered || false))
            displayText: capWin.mode === "colorpicker"
                ? capWin.currentFormatted()
                : (capWin.activeTool === "eyedrop"
                    ? capWin.pickedHex
                    : (capWin.selecting
                        ? (Math.round(capWin.selW) + "×" + Math.round(capWin.selH))
                        : (Math.round(capWin.hoverX + capWin.offX) + ", " + Math.round(capWin.hoverY + capWin.offY))))
        }

        // Bottom floating Color Picker dock (HEX / RGB / HSL + recent swatches + hints)
        ColorPickerDock {
            id: colorPickerDock
            shot: capWin
            visible: capWin.ready && capWin.mode === "colorpicker" && capWin.isToolbarHost
            transform: Translate {
                y: colorPickerDock.visible ? 0 : 28
                Behavior on y { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
            }
        }

        // Top Annotation Toolbar (slides down smoothly)
        AnnotationToolbar {
            id: annoToolbar
            shot: capWin
            visible: capWin.ready && capWin.mode === "screenshot" && capWin.isToolbarHost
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
            visible: capWin.ready && capWin.mode !== "colorpicker" && capWin.isToolbarHost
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
