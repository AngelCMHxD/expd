import QtQuick
import QtQuick.Layouts
import "../../theme"
import "../../services"

Item {
    id: widgetRoot
    property bool cardVisible: true
    anchors.fill: parent
    anchors.margins: 14

    Canvas {
        id: analogCanvas
        anchors.fill: parent
        property color faceCol: Theme.surfaceContainerHigh
        property color tickCol: Theme.alpha(Theme.fgSurfaceVariant, 0.5)
        property color hourCol: Theme.fgSurface
        property color minCol: Theme.primary
        property color secCol: Theme.tertiary
        property int tickRev: 0

        onFaceColChanged: requestPaint()
        onHourColChanged: requestPaint()
        onMinColChanged: requestPaint()
        onSecColChanged: requestPaint()
        onTickRevChanged: requestPaint()
        onWidthChanged: requestPaint()
        onVisibleChanged: if (visible) requestPaint()

        Timer {
            interval: 1000
            running: widgetRoot.cardVisible && widgetRoot.visible
            repeat: true
            onTriggered: analogCanvas.tickRev++
        }

        onPaint: {
            const ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            const cx = width / 2;
            const cy = height / 2;
            const r = Math.min(width, height) / 2 - 4;

            // Clock dial
            ctx.fillStyle = faceCol;
            ctx.beginPath();
            ctx.arc(cx, cy, r, 0, Math.PI * 2);
            ctx.fill();

            // Hour ticks
            for (let i = 0; i < 12; i++) {
                const a = (i / 12) * Math.PI * 2 - Math.PI / 2;
                const major = (i % 3 === 0);
                const r1 = r - (major ? 12 : 8);
                const r2 = r - 4;
                ctx.strokeStyle = major ? hourCol : tickCol;
                ctx.lineWidth = major ? 2.2 : 1.2;
                ctx.lineCap = "round";
                ctx.beginPath();
                ctx.moveTo(cx + Math.cos(a) * r1, cy + Math.sin(a) * r1);
                ctx.lineTo(cx + Math.cos(a) * r2, cy + Math.sin(a) * r2);
                ctx.stroke();
            }

            const now = new Date();
            const sec = now.getSeconds();
            const min = now.getMinutes() + sec / 60;
            const hr = (now.getHours() % 12) + min / 60;

            // Hour hand
            const ha = (hr / 12) * Math.PI * 2 - Math.PI / 2;
            ctx.strokeStyle = hourCol;
            ctx.lineWidth = 4.2;
            ctx.lineCap = "round";
            ctx.beginPath();
            ctx.moveTo(cx, cy);
            ctx.lineTo(cx + Math.cos(ha) * (r * 0.48), cy + Math.sin(ha) * (r * 0.48));
            ctx.stroke();

            // Minute hand
            const ma = (min / 60) * Math.PI * 2 - Math.PI / 2;
            ctx.strokeStyle = minCol;
            ctx.lineWidth = 3.0;
            ctx.lineCap = "round";
            ctx.beginPath();
            ctx.moveTo(cx, cy);
            ctx.lineTo(cx + Math.cos(ma) * (r * 0.72), cy + Math.sin(ma) * (r * 0.72));
            ctx.stroke();

            // Second hand
            const sa = (sec / 60) * Math.PI * 2 - Math.PI / 2;
            ctx.strokeStyle = secCol;
            ctx.lineWidth = 1.5;
            ctx.lineCap = "round";
            ctx.beginPath();
            ctx.moveTo(cx - Math.cos(sa) * 10, cy - Math.sin(sa) * 10);
            ctx.lineTo(cx + Math.cos(sa) * (r * 0.78), cy + Math.sin(sa) * (r * 0.78));
            ctx.stroke();

            // Center hub
            ctx.fillStyle = minCol;
            ctx.beginPath();
            ctx.arc(cx, cy, 4.5, 0, Math.PI * 2);
            ctx.fill();
        }
    }
}
