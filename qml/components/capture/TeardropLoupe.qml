import QtQuick
import "../../theme"

// Teardrop Magnifier Loupe + Floating Color Value Pill.
// Used by CaptureOverlay in both standalone colorpicker mode and screenshot eyedropper tool.
Item {
    id: loupeGroup

    required property var shot
    property bool suppressed: false
    property string displayText: ""

    readonly property bool shouldShow: shot.showLoupe && shot.hasPointerPos && !suppressed
    opacity: shouldShow ? 1.0 : 0.0
    visible: opacity > 0.01
    Behavior on opacity { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }

    readonly property color bodyColor: Theme.darkMode ? Theme.surfaceContainer : "#2A2422"
    readonly property color bodyFg: Theme.darkMode ? Theme.fgSurface : "#F5F2F0"

    readonly property int loupeSize: 92
    readonly property real pinRadius: 70
    readonly property real tipRadius: 10
    readonly property real tipOffset: (pinRadius - tipRadius) * Math.SQRT2
    readonly property real shadowPad: 16
    readonly property real canvasSize: (tipOffset + tipRadius + shadowPad) * 2

    readonly property real pillGap: 6
    readonly property real cursorGap: 24
    readonly property real pillH: 36
    readonly property real tipDist: tipOffset + tipRadius + cursorGap

    // 6-way edge/corner orientation so the loupe never clips off-screen
    readonly property real viewW: parent ? parent.width : 1920
    readonly property real viewH: parent ? parent.height : 1080
    readonly property bool flipDown: (shot.hoverY - tipDist - pinRadius - pillGap - pillH - 10) < 0
    readonly property bool nearLeft: (shot.hoverX - pinRadius - 48) < 0
    readonly property bool nearRight: (shot.hoverX + pinRadius + 48) > viewW

    readonly property real targetTipAngle: {
        if (flipDown) {
            if (nearLeft) return -Math.PI * 0.75;
            if (nearRight) return -Math.PI * 0.25;
            return -Math.PI * 0.5;
        } else {
            if (nearLeft) return Math.PI * 0.75;
            if (nearRight) return Math.PI * 0.25;
            return Math.PI * 0.5;
        }
    }

    property real tipAngle: Math.PI * 0.5
    onTargetTipAngleChanged: {
        if (!shot.hasPointerPos) {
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
        enabled: loupeGroup.shot.hasPointerPos
        NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
    }

    readonly property real screenCx: Math.max(pinRadius + 8, Math.min(viewW - pinRadius - 8, shot.hoverX - tipDist * Math.cos(tipAngle)))
    readonly property real screenCy: Math.max(pinRadius + 8, Math.min(viewH - pinRadius - 8, shot.hoverY - tipDist * Math.sin(tipAngle)))

    function requestLoupePaint() {
        loupeCanvas.requestPaint();
    }

    // Teardrop body + upright chevrons + circular pixel lens
    Item {
        id: teardropContainer
        x: loupeGroup.screenCx - width / 2
        y: loupeGroup.screenCy - height / 2
        width: loupeGroup.canvasSize
        height: loupeGroup.canvasSize

        // GPU-rotated teardrop silhouette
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

        // Upright directional chevrons around the lens rim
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
                    { x: 0, y: -chevR, rot: 0 },
                    { x: chevR, y: 0, rot: Math.PI / 2 },
                    { x: 0, y: chevR, rot: Math.PI },
                    { x: -chevR, y: 0, rot: -Math.PI / 2 }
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

        // Crisp white ring surrounding the circular 9x9 pixel lens
        Rectangle {
            id: loupeRing
            anchors.centerIn: parent
            width: loupeGroup.loupeSize + 10
            height: loupeGroup.loupeSize + 10
            radius: width / 2
            color: "#FFFFFF"

            Canvas {
                id: loupeCanvas
                anchors.centerIn: parent
                width: loupeGroup.loupeSize
                height: loupeGroup.loupeSize
                onPaint: {
                    const ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    const n = loupeGroup.shot.loupeSize;
                    const grid = loupeGroup.shot.loupeGrid;
                    if (!grid || grid.length !== n * n || n <= 0) return;

                    const stepX = width / n;
                    const stepY = height / n;
                    const half = Math.floor(n / 2);

                    ctx.save();
                    ctx.beginPath();
                    ctx.arc(width / 2, height / 2, width / 2, 0, Math.PI * 2);
                    ctx.clip();

                    for (let row = 0; row < n; row++) {
                        for (let col = 0; col < n; col++) {
                            ctx.fillStyle = grid[row * n + col];
                            ctx.fillRect(col * stepX, row * stepY, Math.ceil(stepX), Math.ceil(stepY));
                        }
                    }

                    // Crisp subtle pixel grid lines
                    ctx.strokeStyle = "rgba(255, 255, 255, 0.28)";
                    ctx.lineWidth = 1;
                    for (let i = 1; i < n; i++) {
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
                    ctx.restore();
                }
            }
        }
    }

    // Floating color value pill above (or below when flipped) the teardrop
    Item {
        id: hudPillWrapper
        width: hudPill.width + 16
        height: hudPill.height + 16
        x: Math.max(4, Math.min(loupeGroup.viewW - width - 4, loupeGroup.screenCx - width / 2))
        y: loupeGroup.screenCy + loupeGroup.pillSide * (loupeGroup.pinRadius + loupeGroup.pillGap + hudPill.height / 2) - height / 2

        // Soft drop shadow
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
                text: loupeGroup.displayText
                color: loupeGroup.bodyFg
                font.family: Theme.fontMono
                font.pixelSize: 14
                font.weight: Font.Medium
                font.letterSpacing: 0.4
            }
        }
    }
}
