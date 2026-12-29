import QtQuick
import "../theme"

// Shared rounded-stroke + soft-inner-fill vector icon set ported from expd's
// normalized [-8, +8] 16x16 design grid. Uses a DPR-scaled backing Canvas so
// strokes stay crisp at 1x, 1.25x, 1.5x, 2x, and any resolution/scale.
Item {
    id: iconRoot

    property string name: ""
    property real iconSize: 16
    property color color: Theme.fgSurface
    property color accentColor: Theme.primary
    property color errorColor: Theme.error

    // Stateful icon properties
    property bool stateEnabled: true
    property bool stateConnected: false
    property int stateStrength: 100
    property bool statePowered: true
    property real stateConnT: stateConnected ? 1.0 : 0.0
    property real stateVolume: 0.5
    property bool stateMuted: false
    property bool stateDnd: false
    property bool stateUnread: false
    property bool stateDark: true
    property string stateMode: "balanced"

    // Smooth animated states for audio icons (only trigger repaints on volume/mic icons)
    property real animVolume: stateVolume
    property real animVolMute: (stateMuted || stateVolume <= 0.005) ? 1.0 : 0.0
    property real animMicMute: stateMuted ? 1.0 : 0.0
    Behavior on animVolume { NumberAnimation { duration: 190; easing.type: Easing.OutCubic } }
    Behavior on animVolMute { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
    Behavior on animMicMute { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }

    readonly property real dpr: Math.max(1.0, Number(Screen.devicePixelRatio || 1.0))

    width: iconSize
    height: iconSize

    function requestPaint() { iconCanvas.requestPaint(); }

    onNameChanged: iconCanvas.requestPaint()
    onIconSizeChanged: iconCanvas.requestPaint()
    onDprChanged: iconCanvas.requestPaint()
    onColorChanged: iconCanvas.requestPaint()
    onAccentColorChanged: iconCanvas.requestPaint()
    onErrorColorChanged: iconCanvas.requestPaint()
    onStateEnabledChanged: iconCanvas.requestPaint()
    onStateConnectedChanged: iconCanvas.requestPaint()
    onStateStrengthChanged: iconCanvas.requestPaint()
    onStatePoweredChanged: iconCanvas.requestPaint()
    onStateConnTChanged: iconCanvas.requestPaint()
    onStateVolumeChanged: iconCanvas.requestPaint()
    onStateMutedChanged: iconCanvas.requestPaint()
    onAnimVolumeChanged: if (name === "volume") iconCanvas.requestPaint()
    onAnimVolMuteChanged: if (name === "volume") iconCanvas.requestPaint()
    onAnimMicMuteChanged: if (name === "mic") iconCanvas.requestPaint()
    onStateDndChanged: iconCanvas.requestPaint()
    onStateUnreadChanged: iconCanvas.requestPaint()
    onStateDarkChanged: iconCanvas.requestPaint()
    onStateModeChanged: iconCanvas.requestPaint()
    onWidthChanged: iconCanvas.requestPaint()
    onHeightChanged: iconCanvas.requestPaint()
    Component.onCompleted: iconCanvas.requestPaint()

    function rgba(c, a) {
        return Qt.rgba(c.r, c.g, c.b, a);
    }

    function mixColor(a, b, t) {
        const k = Math.max(0, Math.min(1, t));
        return Qt.rgba(
            a.r + (b.r - a.r) * k,
            a.g + (b.g - a.g) * k,
            a.b + (b.b - a.b) * k,
            1.0
        );
    }

    function roundedRect(ctx, x, y, w, h, r) {
        const rad = Math.min(r, w / 2, h / 2);
        ctx.beginPath();
        ctx.moveTo(x + rad, y);
        ctx.lineTo(x + w - rad, y);
        ctx.quadraticCurveTo(x + w, y, x + w, y + rad);
        ctx.lineTo(x + w, y + h - rad);
        ctx.quadraticCurveTo(x + w, y + h, x + w - rad, y + h);
        ctx.lineTo(x + rad, y + h);
        ctx.quadraticCurveTo(x, y + h, x, y + h - rad);
        ctx.lineTo(x, y + rad);
        ctx.quadraticCurveTo(x, y, x + rad, y);
        ctx.closePath();
    }

    function drawWifi(ctx, fg, enabled, connected, strength) {
        const dotY = 4.35;
        const startAng = -Math.PI * 0.745;
        const endAng = -Math.PI * 0.255;

        function paintArcs(aMul) {
            ctx.lineCap = "round";
            ctx.lineWidth = 1.48;
            const level = (!enabled || !connected) ? 0
                : (strength >= 70 ? 3 : (strength >= 35 ? 2 : 1));
            const radii = [3.75, 6.55, 9.35];
            for (let i = 0; i < radii.length; i++) {
                const lit = enabled && connected && level >= (i + 1);
                ctx.strokeStyle = rgba(fg, (lit ? 0.92 : 0.28) * aMul);
                ctx.beginPath();
                ctx.arc(0, dotY, radii[i], startAng, endAng);
                ctx.stroke();
            }
            ctx.fillStyle = rgba(fg, (enabled && connected ? 0.96 : 0.34) * aMul);
            ctx.beginPath();
            ctx.arc(0, dotY, 1.25, 0, Math.PI * 2);
            ctx.fill();
        }

        if (enabled) {
            paintArcs(1.0);
        } else {
            paintArcs(0.92);
            ctx.save();
            ctx.globalCompositeOperation = "destination-out";
            ctx.lineCap = "round";
            ctx.lineWidth = 3.0;
            ctx.strokeStyle = "rgba(0,0,0,1)";
            ctx.beginPath();
            ctx.moveTo(-5.4, -4.7);
            ctx.lineTo(5.4, 4.9);
            ctx.stroke();
            ctx.restore();

            ctx.strokeStyle = rgba(fg, 0.88);
            ctx.lineCap = "round";
            ctx.lineWidth = 1.42;
            ctx.beginPath();
            ctx.moveTo(-5.4, -4.7);
            ctx.lineTo(5.4, 4.9);
            ctx.stroke();
        }
    }

    function drawEthernet(ctx, fg, accent) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.3;
        ctx.strokeStyle = rgba(fg, 0.86);
        ctx.beginPath();
        ctx.moveTo(0, -1.5); ctx.lineTo(0, 0.6);
        ctx.moveTo(-3.6, 0.6); ctx.lineTo(3.6, 0.6);
        ctx.moveTo(-3.6, 0.6); ctx.lineTo(-3.6, 2.1);
        ctx.moveTo(3.6, 0.6); ctx.lineTo(3.6, 2.1);
        ctx.stroke();

        const boxes = [
            [-2.4, -5.3, 4.8, 3.7],
            [-5.7, 2.0, 4.2, 3.4],
            [1.5, 2.0, 4.2, 3.4]
        ];
        for (let i = 0; i < boxes.length; i++) {
            const b = boxes[i];
            ctx.fillStyle = rgba(accent, 0.42);
            roundedRect(ctx, b[0] + 0.5, b[1] + 0.5, b[2] - 1.0, b[3] - 1.0, 0.9);
            ctx.fill();
            ctx.strokeStyle = rgba(fg, 0.90);
            roundedRect(ctx, b[0], b[1], b[2], b[3], 1.2);
            ctx.stroke();
        }
    }

    function drawBluetooth(ctx, fg, accent, powered, connT) {
        const topY = -5.1;
        const botY = 5.1;
        const lobeX = 3.5;
        const lobeY = 2.45;
        const tailX = -3.2;

        function paintRune(aMul) {
            const fillCol = mixColor(fg, accent, connT);
            ctx.fillStyle = rgba(fillCol, (0.14 + 0.34 * connT) * aMul);
            ctx.beginPath();
            ctx.moveTo(0, topY);
            ctx.lineTo(lobeX, -lobeY);
            ctx.lineTo(0, 0);
            ctx.closePath();
            ctx.fill();

            ctx.beginPath();
            ctx.moveTo(0, 0);
            ctx.lineTo(lobeX, lobeY);
            ctx.lineTo(0, botY);
            ctx.closePath();
            ctx.fill();

            ctx.strokeStyle = rgba(fg, 0.90 * aMul);
            ctx.lineWidth = 1.38;
            ctx.lineCap = "round";
            ctx.lineJoin = "round";
            ctx.beginPath();
            ctx.moveTo(tailX, -lobeY);
            ctx.lineTo(lobeX, lobeY);
            ctx.lineTo(0, botY);
            ctx.lineTo(0, topY);
            ctx.lineTo(lobeX, -lobeY);
            ctx.lineTo(tailX, lobeY);
            ctx.stroke();

            if (powered && connT > 0.02) {
                const dotR = 1.1 * connT;
                ctx.fillStyle = rgba(accent, 0.94 * connT * aMul);
                ctx.beginPath();
                ctx.arc(-5.3, 0, dotR, 0, Math.PI * 2);
                ctx.fill();
                ctx.beginPath();
                ctx.arc(5.6, 0, dotR, 0, Math.PI * 2);
                ctx.fill();
            }
        }

        if (powered) {
            paintRune(1.0);
        } else {
            paintRune(0.55);
            ctx.save();
            ctx.globalCompositeOperation = "destination-out";
            ctx.lineCap = "round";
            ctx.lineWidth = 2.9;
            ctx.strokeStyle = "rgba(0,0,0,1)";
            ctx.beginPath();
            ctx.moveTo(-4.8, -4.7);
            ctx.lineTo(4.8, 4.7);
            ctx.stroke();
            ctx.restore();

            ctx.strokeStyle = rgba(fg, 0.88);
            ctx.lineCap = "round";
            ctx.lineWidth = 1.38;
            ctx.beginPath();
            ctx.moveTo(-4.8, -4.7);
            ctx.lineTo(4.8, 4.7);
            ctx.stroke();
        }
    }

    function clamp01(v) {
        return Math.max(0, Math.min(1, v));
    }

    function drawVolume(ctx, fg, err, vol, muted) {
        const x0 = -7.0;
        const m = clamp01(animVolMute);
        const v = clamp01(animVolume);
        const bodyCol = mixColor(fg, err, m);
        const recoilX = -0.38 * Math.sin(m * Math.PI);

        ctx.save();
        ctx.translate(recoilX, 0);

        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.35;

        function traceSpeaker() {
            ctx.beginPath();
            ctx.moveTo(x0 + 1.1, -2.1);
            ctx.lineTo(x0 + 3.4, -2.1);
            ctx.lineTo(x0 + 6.7, -4.75);
            ctx.lineTo(x0 + 6.7, 4.75);
            ctx.lineTo(x0 + 3.4, 2.1);
            ctx.lineTo(x0 + 1.1, 2.1);
            ctx.closePath();
        }

        traceSpeaker();
        ctx.fillStyle = rgba(bodyCol, 0.24);
        ctx.fill();

        traceSpeaker();
        ctx.strokeStyle = rgba(bodyCol, 0.92);
        ctx.stroke();

        // Sound waves fade, expand, and sweep smoothly with volume & mute state
        const waveVis = 1.0 - m;
        if (waveVis > 0.01) {
            const ox = x0 + 7.2;
            const w1 = clamp01(v / 0.22);
            const w2 = clamp01((v - 0.36) / 0.28);

            ctx.lineWidth = 1.42;
            const r1 = 2.85 - (1.0 - w1 * waveVis) * 0.65;
            const a1 = 0.42 + 0.30 * w1;
            const op1 = (0.25 + 0.67 * w1) * waveVis;
            ctx.strokeStyle = rgba(fg, op1);
            ctx.beginPath();
            ctx.arc(ox, 0, r1, -a1, a1);
            ctx.stroke();

            const r2 = 5.45 - (1.0 - w2 * waveVis) * 0.85;
            const a2 = 0.48 + 0.30 * w2;
            const op2 = (0.22 + 0.70 * w2) * waveVis;
            ctx.strokeStyle = rgba(fg, op2);
            ctx.beginPath();
            ctx.arc(ox, 0, r2, -a2, a2);
            ctx.stroke();
        }

        // Staggered mute X stroke draw-in / retract
        if (m > 0.01) {
            const t1 = clamp01(m / 0.62);
            const t2 = clamp01((m - 0.28) / 0.72);
            ctx.strokeStyle = rgba(err, 0.94 * clamp01(m * 1.4));
            ctx.lineWidth = 1.42;
            if (t1 > 0.01) {
                ctx.beginPath();
                ctx.moveTo(x0 + 9.4, -2.1);
                ctx.lineTo(x0 + 9.4 + (13.2 - 9.4) * t1, -2.1 + 4.2 * t1);
                ctx.stroke();
            }
            if (t2 > 0.01) {
                ctx.beginPath();
                ctx.moveTo(x0 + 13.2, -2.1);
                ctx.lineTo(x0 + 13.2 - (13.2 - 9.4) * t2, -2.1 + 4.2 * t2);
                ctx.stroke();
            }
        }

        ctx.restore();
    }

    function drawMic(ctx, fg, muted) {
        const m = clamp01(animMicMute);
        const aMul = 1.0 - 0.28 * m;

        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.32;
        ctx.fillStyle = rgba(fg, 0.24 * aMul);
        roundedRect(ctx, -1.9, -5.2, 3.8, 6.1, 1.9);
        ctx.fill();
        ctx.strokeStyle = rgba(fg, 0.92 * aMul);
        roundedRect(ctx, -1.9, -5.2, 3.8, 6.1, 1.9);
        ctx.stroke();

        ctx.beginPath();
        ctx.arc(0, -1.0, 3.7, 0, Math.PI);
        ctx.stroke();

        ctx.beginPath();
        ctx.moveTo(0, 2.7); ctx.lineTo(0, 4.9);
        ctx.moveTo(-2.1, 4.9); ctx.lineTo(2.1, 4.9);
        ctx.stroke();

        if (m > 0.01) {
            const x1 = -4.6;
            const y1 = -4.5;
            const x2 = x1 + 9.2 * m;
            const y2 = y1 + 9.0 * m;

            ctx.save();
            ctx.globalCompositeOperation = "destination-out";
            ctx.lineCap = "round";
            ctx.lineWidth = 2.8;
            ctx.strokeStyle = "rgba(0,0,0,1)";
            ctx.beginPath();
            ctx.moveTo(x1, y1);
            ctx.lineTo(x2, y2);
            ctx.stroke();
            ctx.restore();

            ctx.strokeStyle = rgba(fg, 0.95 * clamp01(m * 1.3));
            ctx.lineCap = "round";
            ctx.lineWidth = 1.38;
            ctx.beginPath();
            ctx.moveTo(x1, y1);
            ctx.lineTo(x2, y2);
            ctx.stroke();
        }
    }

    function drawBell(ctx, fg, accent, dnd, unread) {
        const bellAlpha = dnd ? 0.56 : 0.92;
        ctx.lineCap = "round";
        ctx.lineJoin = "round";

        function traceBell() {
            ctx.beginPath();
            ctx.arc(0, -1.35, 3.65, Math.PI, 0);
            ctx.bezierCurveTo(3.65, 1.0, 4.35, 2.05, 5.15, 2.95);
            ctx.lineTo(-5.15, 2.95);
            ctx.bezierCurveTo(-4.35, 2.05, -3.65, 1.0, -3.65, -1.35);
            ctx.closePath();
        }

        traceBell();
        ctx.fillStyle = rgba(fg, dnd ? 0.14 : 0.24);
        ctx.fill();

        traceBell();
        ctx.strokeStyle = rgba(fg, bellAlpha);
        ctx.lineWidth = 1.32;
        ctx.stroke();

        ctx.fillStyle = rgba(fg, bellAlpha);
        ctx.beginPath();
        ctx.arc(0, -5.35, 0.85, 0, Math.PI * 2);
        ctx.fill();

        ctx.lineWidth = 1.32;
        ctx.beginPath();
        ctx.arc(0, 3.35, 1.45, 0.15, Math.PI - 0.15);
        ctx.stroke();

        if (dnd) {
            ctx.save();
            ctx.globalCompositeOperation = "destination-out";
            ctx.lineWidth = 2.8;
            ctx.strokeStyle = "rgba(0,0,0,1)";
            ctx.beginPath();
            ctx.moveTo(-5.2, -4.9);
            ctx.lineTo(5.2, 4.9);
            ctx.stroke();
            ctx.restore();

            ctx.strokeStyle = rgba(fg, 0.90);
            ctx.lineWidth = 1.38;
            ctx.beginPath();
            ctx.moveTo(-5.2, -4.9);
            ctx.lineTo(5.2, 4.9);
            ctx.stroke();
        } else if (unread) {
            const dx = 4.3;
            const dy = -4.3;
            ctx.save();
            ctx.globalCompositeOperation = "destination-out";
            ctx.fillStyle = "rgba(0,0,0,1)";
            ctx.beginPath();
            ctx.arc(dx, dy, 3.1, 0, Math.PI * 2);
            ctx.fill();
            ctx.restore();

            ctx.fillStyle = rgba(accent, 0.98);
            ctx.beginPath();
            ctx.arc(dx, dy, 2.2, 0, Math.PI * 2);
            ctx.fill();
        }
    }

    function drawBrightness(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineWidth = 1.35;
        ctx.fillStyle = rgba(fg, 0.24);
        ctx.beginPath();
        ctx.arc(0, 0, 2.85, 0, Math.PI * 2);
        ctx.fill();

        ctx.strokeStyle = rgba(fg, 0.92);
        ctx.beginPath();
        ctx.arc(0, 0, 2.85, 0, Math.PI * 2);
        ctx.stroke();

        ctx.beginPath();
        for (let i = 0; i < 8; i++) {
            const ang = i * (Math.PI / 4.0);
            const c = Math.cos(ang), s = Math.sin(ang);
            ctx.moveTo(c * 4.75, s * 4.75);
            ctx.lineTo(c * 5.75, s * 5.75);
        }
        ctx.stroke();
    }

    function drawMoon(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.35;

        const c1x = -0.25, c1y = 0.25, r1 = 5.15;
        const c2x = 2.25, c2y = -1.50, r2 = 4.65;
        const dx = c2x - c1x, dy = c2y - c1y;
        const d = Math.hypot(dx, dy);
        const phi = Math.atan2(dy, dx);
        const a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
        const h = Math.sqrt(Math.max(0.0, r1 * r1 - a * a));
        const alpha1 = Math.atan2(h, a);

        const theta1 = phi + alpha1;
        const theta2 = phi - alpha1;
        const h1x = c1x + r1 * Math.cos(theta1), h1y = c1y + r1 * Math.sin(theta1);
        const h2x = c1x + r1 * Math.cos(theta2), h2y = c1y + r1 * Math.sin(theta2);
        const psi1 = Math.atan2(h1y - c2y, h1x - c2x);
        const psi2 = Math.atan2(h2y - c2y, h2x - c2x);

        function traceMoon() {
            ctx.beginPath();
            ctx.arc(c1x, c1y, r1, theta1, theta2 + Math.PI * 2, false);
            ctx.arc(c2x, c2y, r2, psi2, psi1, true);
            ctx.closePath();
        }

        traceMoon();
        ctx.fillStyle = rgba(fg, 0.24);
        ctx.fill();

        traceMoon();
        ctx.strokeStyle = rgba(fg, 0.92);
        ctx.stroke();

        // 4-point sparkle in upper-right hollow
        const sx = 2.75, sy = -2.35, outer = 1.55, inner = 0.42;
        ctx.fillStyle = rgba(fg, 0.90);
        ctx.beginPath();
        ctx.moveTo(sx, sy - outer);
        ctx.lineTo(sx + inner, sy - inner);
        ctx.lineTo(sx + outer, sy);
        ctx.lineTo(sx + inner, sy + inner);
        ctx.lineTo(sx, sy + outer);
        ctx.lineTo(sx - inner, sy + inner);
        ctx.lineTo(sx - outer, sy);
        ctx.lineTo(sx - inner, sy - inner);
        ctx.closePath();
        ctx.fill();
    }

    function drawPowerProfile(ctx, fg, mode) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.35;

        if (mode === "performance") {
            function traceBolt() {
                ctx.beginPath();
                ctx.moveTo(1.2, -5.5);
                ctx.lineTo(-4.0, 0.8);
                ctx.lineTo(-0.2, 0.8);
                ctx.lineTo(-1.2, 5.5);
                ctx.lineTo(4.0, -0.8);
                ctx.lineTo(0.2, -0.8);
                ctx.closePath();
            }
            traceBolt();
            ctx.fillStyle = rgba(fg, 0.26);
            ctx.fill();
            traceBolt();
            ctx.strokeStyle = rgba(fg, 0.92);
            ctx.stroke();
        } else if (mode === "power-saver") {
            function traceLeaf() {
                ctx.beginPath();
                ctx.moveTo(-4.2, 4.4);
                ctx.bezierCurveTo(-5.2, -1.5, -1.0, -5.2, 4.8, -4.8);
                ctx.bezierCurveTo(5.0, 1.0, 1.2, 5.0, -4.2, 4.4);
                ctx.closePath();
            }
            traceLeaf();
            ctx.fillStyle = rgba(fg, 0.24);
            ctx.fill();
            traceLeaf();
            ctx.strokeStyle = rgba(fg, 0.92);
            ctx.stroke();
            ctx.beginPath();
            ctx.moveTo(-4.6, 4.8);
            ctx.lineTo(1.6, -1.4);
            ctx.stroke();
        } else {
            ctx.strokeStyle = rgba(fg, 0.90);
            ctx.beginPath();
            ctx.arc(0, 1.6, 5.2, Math.PI * 0.88, Math.PI * 2.12);
            ctx.stroke();

            ctx.beginPath();
            ctx.moveTo(0, 1.6);
            ctx.lineTo(2.3, -2.0);
            ctx.stroke();

            ctx.fillStyle = rgba(fg, 0.90);
            ctx.beginPath();
            ctx.arc(0, 1.6, 1.15, 0, Math.PI * 2);
            ctx.fill();
        }
    }

    function drawVisualizer(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineWidth = 1.75;
        ctx.strokeStyle = rgba(fg, 0.92);
        const bars = [[-4.2, 2.2], [-1.4, 5.0], [1.4, 3.6], [4.2, 2.8]];
        ctx.beginPath();
        for (let i = 0; i < bars.length; i++) {
            ctx.moveTo(bars[i][0], -bars[i][1]);
            ctx.lineTo(bars[i][0], bars[i][1]);
        }
        ctx.stroke();
    }

    function drawSettings(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.35;

        ctx.fillStyle = rgba(fg, 0.22);
        ctx.beginPath();
        ctx.arc(0, 0, 4.1, 0, Math.PI * 2);
        ctx.fill();

        ctx.strokeStyle = rgba(fg, 0.92);
        ctx.beginPath();
        ctx.arc(0, 0, 3.9, 0, Math.PI * 2);
        ctx.stroke();

        ctx.beginPath();
        ctx.arc(0, 0, 1.6, 0, Math.PI * 2);
        ctx.stroke();

        ctx.beginPath();
        for (let i = 0; i < 6; i++) {
            const ang = i * (Math.PI / 3.0);
            const c = Math.cos(ang), s = Math.sin(ang);
            ctx.moveTo(c * 4.3, s * 4.3);
            ctx.lineTo(c * 5.5, s * 5.5);
        }
        ctx.stroke();
    }

    function drawWallpaper(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.32;

        ctx.fillStyle = rgba(fg, 0.16);
        roundedRect(ctx, -5.5, -4.7, 11.0, 9.4, 2.2);
        ctx.fill();

        ctx.strokeStyle = rgba(fg, 0.90);
        roundedRect(ctx, -5.5, -4.7, 11.0, 9.4, 2.2);
        ctx.stroke();

        ctx.beginPath();
        ctx.moveTo(-4.3, 3.4);
        ctx.lineTo(-1.4, -0.3);
        ctx.lineTo(1.0, 2.2);
        ctx.lineTo(2.8, 0.6);
        ctx.lineTo(4.6, 3.4);
        ctx.stroke();

        ctx.fillStyle = rgba(fg, 0.90);
        ctx.beginPath();
        ctx.arc(2.5, -2.0, 0.95, 0, Math.PI * 2);
        ctx.fill();
    }

    function drawCustomize(ctx, fg) {
        ctx.lineWidth = 1.28;
        const rects = [
            [-5.2, -5.0, 4.3, 5.2, 1.3],
            [0.9, -5.0, 4.3, 3.4, 1.3],
            [-5.2, 1.6, 4.3, 3.4, 1.3],
            [0.9, -0.2, 4.3, 5.2, 1.3]
        ];
        for (let i = 0; i < rects.length; i++) {
            const r = rects[i];
            ctx.fillStyle = rgba(fg, 0.22);
            roundedRect(ctx, r[0], r[1], r[2], r[3], r[4]);
            ctx.fill();
            ctx.strokeStyle = rgba(fg, 0.90);
            roundedRect(ctx, r[0], r[1], r[2], r[3], r[4]);
            ctx.stroke();
        }
    }

    function drawSysmon(ctx, fg) {
        // Activity / pulse waveform — distinct at 16px from gear (settings),
        // framed landscape (wallpaper), bento grid (customize), and vertical bars (visualizer).
        ctx.lineCap = "round";
        ctx.lineJoin = "round";

        ctx.lineWidth = 1.0;
        ctx.strokeStyle = rgba(fg, 0.22);
        ctx.beginPath();
        ctx.moveTo(-5.6, 0.0);
        ctx.lineTo(5.6, 0.0);
        ctx.stroke();

        ctx.lineWidth = 1.55;
        ctx.strokeStyle = rgba(fg, 0.94);
        ctx.beginPath();
        ctx.moveTo(-5.6, 0.0);
        ctx.lineTo(-3.1, 0.0);
        ctx.lineTo(-1.4, -4.7);
        ctx.lineTo(1.4, 4.7);
        ctx.lineTo(3.1, 0.0);
        ctx.lineTo(5.6, 0.0);
        ctx.stroke();
    }

    function drawDisplay(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.32;

        ctx.fillStyle = rgba(fg, 0.18);
        roundedRect(ctx, -5.4, -4.4, 10.8, 7.2, 1.4);
        ctx.fill();

        ctx.strokeStyle = rgba(fg, 0.90);
        roundedRect(ctx, -5.4, -4.4, 10.8, 7.2, 1.4);
        ctx.stroke();

        ctx.beginPath();
        ctx.moveTo(0.0, 2.8);
        ctx.lineTo(0.0, 4.6);
        ctx.moveTo(-2.6, 4.6);
        ctx.lineTo(2.6, 4.6);
        ctx.stroke();
    }

    function drawLock(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.32;

        ctx.strokeStyle = rgba(fg, 0.90);
        ctx.beginPath();
        ctx.arc(0, -2.5, 2.6, Math.PI, 0);
        ctx.moveTo(-2.6, -2.5); ctx.lineTo(-2.6, -0.7);
        ctx.moveTo(2.6, -2.5); ctx.lineTo(2.6, -0.7);
        ctx.stroke();

        ctx.fillStyle = rgba(fg, 0.24);
        roundedRect(ctx, -4.3, -0.7, 8.6, 6.1, 2.0);
        ctx.fill();
        ctx.strokeStyle = rgba(fg, 0.92);
        roundedRect(ctx, -4.3, -0.7, 8.6, 6.1, 2.0);
        ctx.stroke();

        ctx.fillStyle = rgba(fg, 0.92);
        ctx.beginPath();
        ctx.arc(0, 2.3, 0.95, 0, Math.PI * 2);
        ctx.fill();
    }

    function drawPower(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineWidth = 1.42;
        ctx.strokeStyle = rgba(fg, 0.92);
        ctx.beginPath();
        ctx.arc(0, 0.5, 4.7, -Math.PI * 0.26, Math.PI * 1.26);
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(0, -5.3);
        ctx.lineTo(0, -0.4);
        ctx.stroke();
    }

    function drawArrowLeft(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = rgba(fg, 0.92);
        ctx.beginPath();
        ctx.moveTo(4.6, 0); ctx.lineTo(-4.4, 0);
        ctx.moveTo(-0.6, -3.9); ctx.lineTo(-4.5, 0); ctx.lineTo(-0.6, 3.9);
        ctx.stroke();
    }

    function drawRefresh(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.42;
        ctx.strokeStyle = rgba(fg, 0.92);
        const r = 4.6;
        const endAng = -Math.PI * 0.22;
        ctx.beginPath();
        ctx.arc(0, 0, r, Math.PI * 0.22, endAng + Math.PI * 2);
        ctx.stroke();
        const tx = r * Math.cos(endAng), ty = r * Math.sin(endAng);
        ctx.beginPath();
        ctx.moveTo(tx + 0.1, ty - 2.6);
        ctx.lineTo(tx, ty);
        ctx.lineTo(tx - 2.6, ty + 0.1);
        ctx.stroke();
    }

    function drawChevronRight(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.55;
        ctx.strokeStyle = rgba(fg, 0.85);
        ctx.beginPath();
        ctx.moveTo(-2.0, -4.0); ctx.lineTo(2.2, 0); ctx.lineTo(-2.0, 4.0);
        ctx.stroke();
    }

    function drawChevronDown(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.55;
        ctx.strokeStyle = rgba(fg, 0.85);
        ctx.beginPath();
        ctx.moveTo(-3.6, -1.6); ctx.lineTo(0, 2.2); ctx.lineTo(3.6, -1.6);
        ctx.stroke();
    }

    function drawClose(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineWidth = 1.55;
        ctx.strokeStyle = rgba(fg, 0.90);
        ctx.beginPath();
        ctx.moveTo(-3.6, -3.6); ctx.lineTo(3.6, 3.6);
        ctx.moveTo(3.6, -3.6); ctx.lineTo(-3.6, 3.6);
        ctx.stroke();
    }

    function drawCheck(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.7;
        ctx.strokeStyle = rgba(fg, 0.95);
        ctx.beginPath();
        ctx.moveTo(-3.8, 0.3); ctx.lineTo(-1.1, 3.1); ctx.lineTo(4.1, -2.9);
        ctx.stroke();
    }

    function drawApps(ctx, fg) {
        ctx.fillStyle = rgba(fg, 0.95);
        const pts = [-3.8, 0.0, 3.8];
        for (let i = 0; i < pts.length; i++) {
            for (let j = 0; j < pts.length; j++) {
                ctx.beginPath();
                ctx.arc(pts[j], pts[i], 1.15, 0, Math.PI * 2);
                ctx.fill();
            }
        }
    }

    function drawTopBar(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        roundedRect(ctx, -6.1, -4.7, 12.2, 9.4, 2.0);
        ctx.fillStyle = rgba(fg, 0.14);
        ctx.fill();
        ctx.lineWidth = 1.25;
        ctx.strokeStyle = rgba(fg, 0.88);
        ctx.stroke();

        roundedRect(ctx, -4.5, -3.2, 9.0, 2.0, 1.0);
        ctx.fillStyle = rgba(fg, 0.95);
        ctx.fill();
    }

    function drawDock(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        roundedRect(ctx, -6.1, -4.7, 12.2, 9.4, 2.0);
        ctx.fillStyle = rgba(fg, 0.14);
        ctx.fill();
        ctx.lineWidth = 1.25;
        ctx.strokeStyle = rgba(fg, 0.88);
        ctx.stroke();

        roundedRect(ctx, -4.1, 1.4, 8.2, 2.0, 1.0);
        ctx.fillStyle = rgba(fg, 0.95);
        ctx.fill();
    }

    function drawPalette(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.3;

        function tracePalette() {
            ctx.beginPath();
            ctx.moveTo(0.0, -5.4);
            ctx.bezierCurveTo(3.2, -5.4, 5.6, -3.1, 5.6, -0.2);
            ctx.bezierCurveTo(5.6, 1.4, 4.4, 2.3, 3.0, 2.3);
            ctx.lineTo(1.9, 2.3);
            ctx.bezierCurveTo(1.2, 2.3, 0.9, 2.8, 1.2, 3.4);
            ctx.bezierCurveTo(1.6, 4.1, 1.2, 5.4, -0.1, 5.4);
            ctx.bezierCurveTo(-3.2, 5.4, -5.6, 3.0, -5.6, 0.0);
            ctx.bezierCurveTo(-5.6, -3.0, -3.1, -5.4, 0.0, -5.4);
            ctx.closePath();
        }

        tracePalette();
        ctx.fillStyle = rgba(fg, 0.20);
        ctx.fill();
        tracePalette();
        ctx.strokeStyle = rgba(fg, 0.92);
        ctx.stroke();

        // Three paint swatch dots
        ctx.fillStyle = rgba(fg, 0.94);
        const dots = [[-2.6, -0.9], [-0.8, -2.9], [2.0, -2.1]];
        for (let i = 0; i < dots.length; i++) {
            ctx.beginPath();
            ctx.arc(dots[i][0], dots[i][1], 0.88, 0, Math.PI * 2);
            ctx.fill();
        }
    }

    function drawTemplate(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.25;

        // Back card
        ctx.fillStyle = rgba(fg, 0.14);
        roundedRect(ctx, -2.2, -5.3, 7.6, 8.2, 1.6);
        ctx.fill();
        ctx.strokeStyle = rgba(fg, 0.65);
        roundedRect(ctx, -2.2, -5.3, 7.6, 8.2, 1.6);
        ctx.stroke();

        // Cutout behind front card for crisp overlap
        ctx.save();
        ctx.globalCompositeOperation = "destination-out";
        ctx.fillStyle = "rgba(0,0,0,1)";
        roundedRect(ctx, -6.0, -3.4, 8.8, 9.4, 2.0);
        ctx.fill();
        ctx.restore();

        // Front swatch card
        ctx.fillStyle = rgba(fg, 0.24);
        roundedRect(ctx, -5.4, -2.8, 7.6, 8.2, 1.6);
        ctx.fill();
        ctx.strokeStyle = rgba(fg, 0.92);
        roundedRect(ctx, -5.4, -2.8, 7.6, 8.2, 1.6);
        ctx.stroke();

        // Palette lines inside front card
        ctx.fillStyle = rgba(fg, 0.92);
        roundedRect(ctx, -3.8, -1.1, 4.4, 1.5, 0.7);
        ctx.fill();
        ctx.strokeStyle = rgba(fg, 0.85);
        ctx.lineWidth = 1.15;
        ctx.beginPath();
        ctx.moveTo(-3.6, 2.0); ctx.lineTo(0.4, 2.0);
        ctx.moveTo(-3.6, 3.6); ctx.lineTo(-1.1, 3.6);
        ctx.stroke();
    }

    function drawScreenshot(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.38;
        ctx.strokeStyle = rgba(fg, 0.92);

        // Four viewfinder corner brackets
        const m = 5.3, c = 2.4;
        ctx.beginPath();
        // Top-left
        ctx.moveTo(-m, -m + c); ctx.lineTo(-m, -m); ctx.lineTo(-m + c, -m);
        // Top-right
        ctx.moveTo(m - c, -m); ctx.lineTo(m, -m); ctx.lineTo(m, -m + c);
        // Bottom-right
        ctx.moveTo(m, m - c); ctx.lineTo(m, m); ctx.lineTo(m - c, m);
        // Bottom-left
        ctx.moveTo(-m + c, m); ctx.lineTo(-m, m); ctx.lineTo(-m, m - c);
        ctx.stroke();

        // Center lens ring + fill
        ctx.fillStyle = rgba(fg, 0.24);
        ctx.beginPath();
        ctx.arc(0, 0, 2.45, 0, Math.PI * 2);
        ctx.fill();
        ctx.strokeStyle = rgba(fg, 0.94);
        ctx.lineWidth = 1.3;
        ctx.beginPath();
        ctx.arc(0, 0, 2.45, 0, Math.PI * 2);
        ctx.stroke();
    }

    function drawPlugin(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.28;

        function tracePuzzle() {
            ctx.beginPath();
            ctx.moveTo(-4.4, -3.4);
            // Top edge with knob
            ctx.lineTo(-1.7, -3.4);
            ctx.bezierCurveTo(-1.7, -5.8, 1.3, -5.8, 1.3, -3.4);
            ctx.lineTo(3.4, -3.4);
            // Right edge with knob
            ctx.lineTo(3.4, -1.2);
            ctx.bezierCurveTo(5.8, -1.2, 5.8, 1.8, 3.4, 1.8);
            ctx.lineTo(3.4, 4.4);
            // Bottom edge (straight)
            ctx.lineTo(-4.4, 4.4);
            // Left edge with inward notch
            ctx.lineTo(-4.4, 1.6);
            ctx.bezierCurveTo(-2.5, 1.6, -2.5, -1.0, -4.4, -1.0);
            ctx.closePath();
        }

        tracePuzzle();
        ctx.fillStyle = rgba(fg, 0.22);
        ctx.fill();
        tracePuzzle();
        ctx.strokeStyle = rgba(fg, 0.92);
        ctx.stroke();
    }

    function drawUmbriel(ctx, fg) {
        // Derived from official umbriel.svg logo, normalized to [-6, +6].
        ctx.fillStyle = rgba(fg, 0.94);
        ctx.beginPath();
        // Outer outline
        ctx.moveTo(0.37, -4.32);
        ctx.bezierCurveTo(0.67, -4.21, 1.07, -4.32, 1.82, -3.89);
        ctx.bezierCurveTo(2.48, -3.42, 2.86, -2.77, 3.01, -1.99);
        ctx.bezierCurveTo(3.12, -1.41, 3.07, -0.85, 2.97, -0.28);
        ctx.bezierCurveTo(2.91, 0.06, 2.85, 0.43, 3.09, 0.74);
        ctx.bezierCurveTo(3.17, 0.84, 3.28, 0.9, 3.4, 0.92);
        ctx.bezierCurveTo(4.12, 1.06, 4.49, 0.61, 4.82, 0.09);
        ctx.bezierCurveTo(5.03, -0.24, 5.36, -0.38, 5.68, -0.2);
        ctx.bezierCurveTo(5.88, -0.09, 5.99, 0.08, 6.0, 0.3);
        ctx.bezierCurveTo(6.0, 0.56, 6.0, 0.83, 5.97, 1.09);
        ctx.bezierCurveTo(5.91, 1.59, 5.79, 2.07, 5.62, 2.54);
        ctx.bezierCurveTo(5.35, 3.29, 4.96, 3.97, 4.42, 4.57);
        ctx.bezierCurveTo(4.01, 5.04, 3.5, 5.43, 2.94, 5.7);
        ctx.bezierCurveTo(2.41, 5.95, 1.88, 6.15, 1.3, 6.2);
        ctx.bezierCurveTo(0.79, 6.23, 0.27, 6.25, -0.24, 6.21);
        ctx.bezierCurveTo(-0.77, 6.17, -1.3, 6.07, -1.8, 5.91);
        ctx.bezierCurveTo(-2.46, 5.69, -3.07, 5.35, -3.62, 4.93);
        ctx.bezierCurveTo(-4.4, 4.31, -5.03, 3.52, -5.46, 2.61);
        ctx.bezierCurveTo(-5.67, 2.16, -5.81, 1.68, -5.89, 1.18);
        ctx.bezierCurveTo(-5.95, 0.81, -6.0, 0.44, -6.0, 0.07);
        ctx.bezierCurveTo(-5.98, -0.57, -5.88, -1.2, -5.7, -1.81);
        ctx.bezierCurveTo(-5.26, -3.28, -4.28, -4.53, -2.95, -5.29);
        ctx.bezierCurveTo(-2.38, -5.62, -1.77, -5.85, -1.12, -5.97);
        ctx.bezierCurveTo(-0.6, -6.07, -0.07, -6.09, 0.45, -6.04);
        ctx.bezierCurveTo(0.76, -6.01, 1.06, -5.95, 1.36, -5.88);
        ctx.bezierCurveTo(1.75, -5.78, 1.93, -5.37, 1.71, -5.1);
        ctx.bezierCurveTo(1.45, -4.86, 0.66, -4.57, 0.37, -4.32);
        ctx.closePath();
        // Body cutout
        ctx.moveTo(-2.84, 0.88);
        ctx.bezierCurveTo(-2.63, 2.37, -2.29, 3.23, -1.05, 4.41);
        ctx.bezierCurveTo(-0.28, 5.04, 0.73, 5.45, 1.77, 5.33);
        ctx.bezierCurveTo(2.67, 5.24, 3.37, 4.75, 3.97, 4.09);
        ctx.bezierCurveTo(4.04, 4.01, 4.12, 3.93, 4.19, 3.84);
        ctx.bezierCurveTo(4.7, 3.19, 5.03, 2.45, 5.21, 1.64);
        ctx.bezierCurveTo(5.3, 1.25, 5.37, 0.85, 5.34, 0.45);
        ctx.lineTo(5.36, 0.44);
        ctx.bezierCurveTo(5.31, 0.5, 5.28, 0.55, 5.24, 0.61);
        ctx.bezierCurveTo(4.99, 1.01, 4.65, 1.31, 4.21, 1.49);
        ctx.bezierCurveTo(3.5, 1.79, 2.81, 1.58, 2.46, 0.95);
        ctx.bezierCurveTo(2.27, 0.61, 2.24, 0.24, 2.29, -0.14);
        ctx.bezierCurveTo(2.34, -0.51, 2.42, -0.87, 2.42, -1.25);
        ctx.bezierCurveTo(2.42, -2.23, 2.07, -3.05, 1.15, -3.5);
        ctx.bezierCurveTo(0.21, -3.97, -0.71, -3.86, -1.53, -3.2);
        ctx.bezierCurveTo(-2.8, -2.2, -2.98, -0.58, -2.84, 0.88);
        ctx.closePath();
        // Crescent cutout
        ctx.moveTo(1.08, -5.25);
        ctx.bezierCurveTo(1.01, -5.28, 0.98, -5.29, 0.95, -5.29);
        ctx.bezierCurveTo(-0.32, -5.54, -1.51, -5.35, -2.63, -4.72);
        ctx.bezierCurveTo(-4.61, -3.59, -5.72, -1.13, -5.22, 1.18);
        ctx.bezierCurveTo(-4.74, 3.37, -3.36, 4.75, -1.23, 5.39);
        ctx.bezierCurveTo(-1.08, 5.43, -0.93, 5.47, -0.73, 5.47);
        ctx.bezierCurveTo(-1.12, 5.24, -1.46, 5.01, -1.76, 4.73);
        ctx.bezierCurveTo(-3.19, 3.36, -3.78, 1.67, -3.64, -0.28);
        ctx.bezierCurveTo(-3.48, -2.57, -1.96, -4.43, 0.24, -5.06);
        ctx.bezierCurveTo(0.51, -5.14, 0.79, -5.2, 1.08, -5.25);
        ctx.closePath();
        ctx.fill("evenodd");

        // Soft fill inside ghost body
        ctx.fillStyle = rgba(fg, 0.20);
        ctx.beginPath();
        ctx.moveTo(-2.84, 0.88);
        ctx.bezierCurveTo(-2.63, 2.37, -2.29, 3.23, -1.05, 4.41);
        ctx.bezierCurveTo(-0.28, 5.04, 0.73, 5.45, 1.77, 5.33);
        ctx.bezierCurveTo(2.67, 5.24, 3.37, 4.75, 3.97, 4.09);
        ctx.bezierCurveTo(4.04, 4.01, 4.12, 3.93, 4.19, 3.84);
        ctx.bezierCurveTo(4.7, 3.19, 5.03, 2.45, 5.21, 1.64);
        ctx.bezierCurveTo(5.3, 1.25, 5.37, 0.85, 5.34, 0.45);
        ctx.lineTo(5.36, 0.44);
        ctx.bezierCurveTo(5.31, 0.5, 5.28, 0.55, 5.24, 0.61);
        ctx.bezierCurveTo(4.99, 1.01, 4.65, 1.31, 4.21, 1.49);
        ctx.bezierCurveTo(3.5, 1.79, 2.81, 1.58, 2.46, 0.95);
        ctx.bezierCurveTo(2.27, 0.61, 2.24, 0.24, 2.29, -0.14);
        ctx.bezierCurveTo(2.34, -0.51, 2.42, -0.87, 2.42, -1.25);
        ctx.bezierCurveTo(2.42, -2.23, 2.07, -3.05, 1.15, -3.5);
        ctx.bezierCurveTo(0.21, -3.97, -0.71, -3.86, -1.53, -3.2);
        ctx.bezierCurveTo(-2.8, -2.2, -2.98, -0.58, -2.84, 0.88);
        ctx.closePath();
        ctx.fill();

        // Eye dot
        ctx.fillStyle = rgba(fg, 0.95);
        ctx.beginPath();
        ctx.arc(1.1, -1.39, 0.52, 0, Math.PI * 2);
        ctx.fill();

        // Winking eye + smile
        ctx.strokeStyle = rgba(fg, 0.95);
        ctx.lineCap = "round";
        ctx.lineWidth = 0.72;
        ctx.beginPath();
        ctx.arc(-0.7, -1.0, 0.58, Math.PI * 1.15, Math.PI * 1.85);
        ctx.stroke();
        ctx.lineWidth = 0.62;
        ctx.beginPath();
        ctx.arc(0.25, -0.95, 1.0, Math.PI * 0.26, Math.PI * 0.74);
        ctx.stroke();
    }

    function drawGameMode(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";

        // Rounded gamepad silhouette
        ctx.fillStyle = rgba(fg, 0.18);
        ctx.strokeStyle = rgba(fg, 0.94);
        ctx.lineWidth = 1.35;
        ctx.beginPath();
        ctx.moveTo(-3.6, -3.0);
        ctx.lineTo(3.6, -3.0);
        ctx.quadraticCurveTo(5.8, -3.0, 6.2, -0.5);
        ctx.lineTo(6.6, 2.5);
        ctx.quadraticCurveTo(6.7, 4.4, 4.8, 4.4);
        ctx.quadraticCurveTo(3.6, 4.4, 2.8, 3.0);
        ctx.lineTo(2.1, 1.9);
        ctx.lineTo(-2.1, 1.9);
        ctx.lineTo(-2.8, 3.0);
        ctx.quadraticCurveTo(-3.6, 4.4, -4.8, 4.4);
        ctx.quadraticCurveTo(-6.7, 4.4, -6.6, 2.5);
        ctx.lineTo(-6.2, -0.5);
        ctx.quadraticCurveTo(-5.8, -3.0, -3.6, -3.0);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();

        // D-pad on left
        ctx.lineWidth = 1.15;
        ctx.beginPath();
        ctx.moveTo(-4.1, -0.6);
        ctx.lineTo(-2.1, -0.6);
        ctx.moveTo(-3.1, -1.6);
        ctx.lineTo(-3.1, 0.4);
        ctx.stroke();

        // Two action buttons on right
        ctx.fillStyle = rgba(fg, 0.95);
        ctx.beginPath();
        ctx.arc(3.8, -1.2, 0.72, 0, Math.PI * 2);
        ctx.arc(2.4, 0.1, 0.72, 0, Math.PI * 2);
        ctx.fill();
    }

    function drawFolder(ctx, fg) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.lineWidth = 1.35;

        function traceFolder() {
            ctx.beginPath();
            ctx.moveTo(-5.8, -3.5);
            ctx.quadraticCurveTo(-5.8, -4.7, -4.6, -4.7);
            ctx.lineTo(-1.4, -4.7);
            ctx.lineTo(0.0, -3.2);
            ctx.lineTo(4.6, -3.2);
            ctx.quadraticCurveTo(5.8, -3.2, 5.8, -2.0);
            ctx.lineTo(5.8, 3.6);
            ctx.quadraticCurveTo(5.8, 4.8, 4.6, 4.8);
            ctx.lineTo(-4.6, 4.8);
            ctx.quadraticCurveTo(-5.8, 4.8, -5.8, 3.6);
            ctx.closePath();
        }

        ctx.fillStyle = rgba(fg, 0.16);
        traceFolder();
        ctx.fill();

        ctx.strokeStyle = rgba(fg, 0.90);
        traceFolder();
        ctx.stroke();
    }

    function drawSounds(ctx, fg, accent, enabled) {
        ctx.lineCap = "round";
        ctx.lineJoin = "round";

        function paintPulse(aMul) {
            // Soft tactile acoustic core
            ctx.fillStyle = rgba(enabled ? accent : fg, (enabled ? 0.30 : 0.16) * aMul);
            ctx.beginPath();
            ctx.arc(0, 0, 2.05, 0, Math.PI * 2);
            ctx.fill();

            ctx.strokeStyle = rgba(fg, 0.94 * aMul);
            ctx.lineWidth = 1.32;
            ctx.beginPath();
            ctx.arc(0, 0, 2.05, 0, Math.PI * 2);
            ctx.stroke();

            // Symmetrical inner & outer acoustic ripples
            const radii = [4.15, 6.25];
            const spans = [0.27 * Math.PI, 0.23 * Math.PI];
            const alphas = [0.90, 0.64];
            ctx.lineWidth = 1.36;
            for (let i = 0; i < radii.length; i++) {
                ctx.strokeStyle = rgba(fg, alphas[i] * aMul);
                ctx.beginPath();
                ctx.arc(0, 0, radii[i], -spans[i], spans[i]);
                ctx.stroke();
                ctx.beginPath();
                ctx.arc(0, 0, radii[i], Math.PI - spans[i], Math.PI + spans[i]);
                ctx.stroke();
            }
        }

        if (enabled) {
            paintPulse(1.0);
        } else {
            paintPulse(0.62);
            ctx.save();
            ctx.globalCompositeOperation = "destination-out";
            ctx.lineCap = "round";
            ctx.lineWidth = 2.9;
            ctx.strokeStyle = "rgba(0,0,0,1)";
            ctx.beginPath();
            ctx.moveTo(-5.0, -4.8);
            ctx.lineTo(5.0, 4.8);
            ctx.stroke();
            ctx.restore();

            ctx.strokeStyle = rgba(fg, 0.88);
            ctx.lineCap = "round";
            ctx.lineWidth = 1.38;
            ctx.beginPath();
            ctx.moveTo(-5.0, -4.8);
            ctx.lineTo(5.0, 4.8);
            ctx.stroke();
        }
    }

    Canvas {
        id: iconCanvas
        width: Math.max(1, Math.round(iconRoot.iconSize * iconRoot.dpr))
        height: Math.max(1, Math.round(iconRoot.iconSize * iconRoot.dpr))
        transformOrigin: Item.TopLeft
        scale: iconRoot.iconSize / width
        antialiasing: true
        smooth: true
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()

        onPaint: {
            const ctx = getContext("2d");
            ctx.setTransform(1, 0, 0, 1, 0, 0);
            ctx.clearRect(0, 0, width, height);
            if (!iconRoot.name || width <= 0 || height <= 0) return;

            ctx.save();
            ctx.translate(width / 2, height / 2);
            const sc = Math.min(width, height) / 16.0;
            ctx.scale(sc, sc);

            const n = iconRoot.name;
            if (n === "wifi") iconRoot.drawWifi(ctx, iconRoot.color, iconRoot.stateEnabled, iconRoot.stateConnected, iconRoot.stateStrength);
            else if (n === "ethernet") iconRoot.drawEthernet(ctx, iconRoot.color, iconRoot.accentColor);
            else if (n === "bluetooth") iconRoot.drawBluetooth(ctx, iconRoot.color, iconRoot.accentColor, iconRoot.statePowered, iconRoot.stateConnT);
            else if (n === "volume") iconRoot.drawVolume(ctx, iconRoot.color, iconRoot.errorColor, iconRoot.stateVolume, iconRoot.stateMuted);
            else if (n === "mic") iconRoot.drawMic(ctx, iconRoot.color, iconRoot.stateMuted);
            else if (n === "bell") iconRoot.drawBell(ctx, iconRoot.color, iconRoot.accentColor, iconRoot.stateDnd, iconRoot.stateUnread);
            else if (n === "brightness") iconRoot.drawBrightness(ctx, iconRoot.color);
            else if (n === "moon") iconRoot.drawMoon(ctx, iconRoot.color);
            else if (n === "themeSwitch") {
                if (iconRoot.stateDark) iconRoot.drawMoon(ctx, iconRoot.color);
                else iconRoot.drawBrightness(ctx, iconRoot.color);
            }
            else if (n === "powerProfile") iconRoot.drawPowerProfile(ctx, iconRoot.color, iconRoot.stateMode);
            else if (n === "bolt") iconRoot.drawPowerProfile(ctx, iconRoot.color, "performance");
            else if (n === "visualizer") iconRoot.drawVisualizer(ctx, iconRoot.color);
            else if (n === "settings") iconRoot.drawSettings(ctx, iconRoot.color);
            else if (n === "wallpaper") iconRoot.drawWallpaper(ctx, iconRoot.color);
            else if (n === "customize") iconRoot.drawCustomize(ctx, iconRoot.color);
            else if (n === "sysmon") iconRoot.drawSysmon(ctx, iconRoot.color);
            else if (n === "display") iconRoot.drawDisplay(ctx, iconRoot.color);
            else if (n === "lock") iconRoot.drawLock(ctx, iconRoot.color);
            else if (n === "power") iconRoot.drawPower(ctx, iconRoot.color);
            else if (n === "arrowLeft") iconRoot.drawArrowLeft(ctx, iconRoot.color);
            else if (n === "refresh") iconRoot.drawRefresh(ctx, iconRoot.color);
            else if (n === "folder") iconRoot.drawFolder(ctx, iconRoot.color);
            else if (n === "chevronRight") iconRoot.drawChevronRight(ctx, iconRoot.color);
            else if (n === "chevronDown") iconRoot.drawChevronDown(ctx, iconRoot.color);
            else if (n === "close") iconRoot.drawClose(ctx, iconRoot.color);
            else if (n === "check") iconRoot.drawCheck(ctx, iconRoot.color);
            else if (n === "apps") iconRoot.drawApps(ctx, iconRoot.color);
            else if (n === "topBar") iconRoot.drawTopBar(ctx, iconRoot.color);
            else if (n === "dock") iconRoot.drawDock(ctx, iconRoot.color);
            else if (n === "palette") iconRoot.drawPalette(ctx, iconRoot.color);
            else if (n === "template") iconRoot.drawTemplate(ctx, iconRoot.color);
            else if (n === "screenshot") iconRoot.drawScreenshot(ctx, iconRoot.color);
            else if (n === "plugin") iconRoot.drawPlugin(ctx, iconRoot.color);
            else if (n === "umbriel") iconRoot.drawUmbriel(ctx, iconRoot.color);
            else if (n === "sounds") iconRoot.drawSounds(ctx, iconRoot.color, iconRoot.accentColor, iconRoot.stateEnabled);
            else if (n === "gamemode") iconRoot.drawGameMode(ctx, iconRoot.color);

            ctx.restore();
        }
    }
}
