import QtQuick

// Exact v1 annotation canvas: pen, highlighter, line, arrow, rect, ellipse, text, number stamps.
Canvas {
    id: annoCanvas
    required property var shot
    anchors.fill: parent

    function drawStroke(ctx, s) {
        if (!s) return;
        ctx.save();
        ctx.strokeStyle = s.color;
        ctx.fillStyle = s.color;
        ctx.lineWidth = s.width;
        ctx.lineCap = "round";
        ctx.lineJoin = "round";
        ctx.globalAlpha = (s.tool === "highlighter") ? 0.42 : 1.0;

        if (s.tool === "pen" || s.tool === "highlighter") {
            const pts = s.points || [];
            if (pts.length === 1) {
                ctx.beginPath();
                ctx.arc(pts[0][0], pts[0][1], s.width / 2, 0, Math.PI * 2);
                ctx.fill();
            } else if (pts.length >= 2) {
                ctx.beginPath();
                ctx.moveTo(pts[0][0], pts[0][1]);
                for (let i = 1; i < pts.length; i++) {
                    ctx.lineTo(pts[i][0], pts[i][1]);
                }
                ctx.stroke();
            }
        } else if (s.tool === "line") {
            ctx.beginPath();
            ctx.moveTo(s.x1, s.y1);
            ctx.lineTo(s.x2, s.y2);
            ctx.stroke();
        } else if (s.tool === "arrow") {
            const angle = Math.atan2(s.y2 - s.y1, s.x2 - s.x1);
            const headLen = Math.max(14, s.width * 3.0);
            ctx.beginPath();
            ctx.moveTo(s.x1, s.y1);
            ctx.lineTo(s.x2, s.y2);
            ctx.stroke();

            ctx.beginPath();
            ctx.moveTo(s.x2 - headLen * Math.cos(angle - Math.PI / 5.2), s.y2 - headLen * Math.sin(angle - Math.PI / 5.2));
            ctx.lineTo(s.x2, s.y2);
            ctx.lineTo(s.x2 - headLen * Math.cos(angle + Math.PI / 5.2), s.y2 - headLen * Math.sin(angle + Math.PI / 5.2));
            ctx.stroke();
        } else if (s.tool === "text") {
            ctx.font = "bold " + (s.size || 24) + "px sans-serif";
            ctx.textBaseline = "top";
            ctx.fillText(s.text || "", s.x, s.y);
        } else if (s.tool === "number") {
            const rad = s.radius || 14;
            ctx.beginPath();
            ctx.arc(s.x, s.y, rad, 0, Math.PI * 2);
            ctx.fill();
            ctx.fillStyle = annoCanvas.shot.contrastColor(s.color);
            ctx.font = "bold " + Math.round(rad * 1.15) + "px sans-serif";
            ctx.textAlign = "center";
            ctx.textBaseline = "middle";
            ctx.fillText(String(s.num || 1), s.x, s.y + 0.5);
        } else if (s.tool === "rect") {
            const rx = Math.min(s.x1, s.x2);
            const ry = Math.min(s.y1, s.y2);
            const rw = Math.abs(s.x2 - s.x1);
            const rh = Math.abs(s.y2 - s.y1);
            ctx.strokeRect(rx, ry, rw, rh);
        } else if (s.tool === "ellipse") {
            const cx = (s.x1 + s.x2) / 2;
            const cy = (s.y1 + s.y2) / 2;
            const rx = Math.max(1, Math.abs(s.x2 - s.x1) / 2);
            const ry = Math.max(1, Math.abs(s.y2 - s.y1) / 2);
            ctx.beginPath();
            ctx.ellipse(cx - rx, cy - ry, rx * 2, ry * 2);
            ctx.stroke();
        }
        ctx.restore();
    }

    Connections {
        target: annoCanvas.shot.session
        function onAnnoTickChanged() { annoCanvas.requestPaint(); }
    }

    onPaint: {
        const ctx = getContext("2d");
        ctx.clearRect(0, 0, width, height);
        ctx.save();
        ctx.translate(-annoCanvas.shot.offX, -annoCanvas.shot.offY);
        const list = annoCanvas.shot.annotations || [];
        for (let i = 0; i < list.length; i++) {
            drawStroke(ctx, list[i]);
        }
        if (annoCanvas.shot.currentStroke) {
            if (!annoCanvas.shot.currentStroke.points) {
                drawStroke(ctx, {
                    tool: annoCanvas.shot.currentStroke.tool,
                    color: annoCanvas.shot.currentStroke.color,
                    width: annoCanvas.shot.currentStroke.width,
                    x1: annoCanvas.shot.currentStroke.x1,
                    y1: annoCanvas.shot.currentStroke.y1,
                    x2: annoCanvas.shot.visShapeX2,
                    y2: annoCanvas.shot.visShapeY2
                });
            } else {
                drawStroke(ctx, annoCanvas.shot.currentStroke);
            }
        }
        ctx.restore();
    }
}
