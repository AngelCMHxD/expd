import QtQuick
import QtQuick.Layouts
import "../../theme"

// Live system monitor subpage (CPU, Memory, GPU, Network, System, Resources, Hardware).
// Data comes from the Rust `sysmon` sampler, which only runs while this page is visible.
ColumnLayout {
    id: root
    spacing: 10

    readonly property var d: Core.sysmon || ({})
    readonly property int maxSamples: d.maxSamples || 60

    function formatRate(kbps) {
        const v = Number(kbps || 0);
        if (v >= 1024) return (v / 1024).toFixed(1) + " MB/s";
        return v.toFixed(1) + " kB/s";
    }

    component StatBadge: Item {
        id: sBadge
        property string icon: ""
        property string text: ""
        property color color: Theme.primary
        property string tip: ""
        implicitWidth: sbRow.implicitWidth
        implicitHeight: sbRow.implicitHeight

        RowLayout {
            id: sbRow
            spacing: 4
            Text { text: sBadge.icon; color: sBadge.color; font.family: Theme.fontMono; font.pixelSize: 12 }
            Text {
                text: sBadge.text
                color: sBadge.color
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }

        HoverHandler { id: sbHover }

        Rectangle {
            visible: sbHover.hovered && sBadge.tip.length > 0
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.top
            anchors.bottomMargin: 6
            height: 22
            width: sbTipTxt.implicitWidth + 14
            radius: 8
            color: Theme.surfaceContainerHighest
            border.width: 1
            border.color: Theme.glassBorder
            z: 50

            Text {
                id: sbTipTxt
                anchors.centerIn: parent
                text: sBadge.tip
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Medium
            }
        }
    }

    component MonitorCard: Rectangle {
        default property alias cardContent: innerCol.data
        property string title: ""

        Layout.fillWidth: true
        radius: Theme.radiusMedium
        color: Theme.alpha(Theme.surfaceContainerLow, 0.72)
        border.width: 1
        border.color: Theme.glassBorder
        implicitHeight: innerCol.implicitHeight + 24

        ColumnLayout {
            id: innerCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 12
            spacing: 8

            Text {
                visible: title.length > 0
                text: title
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }
        }
    }

    // Smooth line chart (1 or 2 series), newest sample pinned to the right edge
    component SparkChart: Canvas {
        id: chart
        property var seriesA: []
        property var seriesB: []
        property color colorA: Theme.primary
        property color colorB: Theme.error
        property real maxValue: 100
        property bool autoScale: false
        property bool fillA: true
        property bool fillB: false

        Layout.fillWidth: true
        Layout.preferredHeight: 62

        onSeriesAChanged: requestPaint()
        onSeriesBChanged: requestPaint()
        onColorAChanged: requestPaint()
        onColorBChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()

        function drawSeries(ctx, data, col, maxVal, withFill) {
            if (!data || data.length < 2) return;
            const n = data.length;
            const w = width;
            const h = height;
            const padY = 4;
            const usableH = Math.max(1, h - padY * 2);
            const slots = Math.max(1, root.maxSamples - 1);

            function xAt(i) { return ((root.maxSamples - n + i) / slots) * w; }
            function yAt(v) {
                const ratio = Math.max(0, Math.min(1, v / maxVal));
                return h - padY - ratio * usableH;
            }
            function trace() {
                ctx.beginPath();
                ctx.moveTo(xAt(0), yAt(data[0]));
                for (let i = 1; i < n; i++) {
                    const x0 = xAt(i - 1);
                    const y0 = yAt(data[i - 1]);
                    const x1 = xAt(i);
                    const y1 = yAt(data[i]);
                    const cx = (x0 + x1) / 2;
                    ctx.bezierCurveTo(cx, y0, cx, y1, x1, y1);
                }
            }

            trace();
            if (withFill) {
                let minY = h;
                for (let i = 0; i < n; i++) {
                    const yy = yAt(data[i]);
                    if (yy < minY) minY = yy;
                }
                ctx.save();
                ctx.lineTo(xAt(n - 1), h);
                ctx.lineTo(xAt(0), h);
                ctx.closePath();
                const grad = ctx.createLinearGradient(0, Math.min(minY, h - 8), 0, h);
                grad.addColorStop(0, Qt.rgba(col.r, col.g, col.b, 0.28));
                grad.addColorStop(1, Qt.rgba(col.r, col.g, col.b, 0.0));
                ctx.fillStyle = grad;
                ctx.fill();
                ctx.restore();
                trace();
            }

            ctx.strokeStyle = col;
            ctx.lineWidth = 2.0;
            ctx.lineCap = "round";
            ctx.lineJoin = "round";
            ctx.stroke();
        }

        onPaint: {
            const ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);

            let top = maxValue;
            if (autoScale) {
                let m = 10;
                for (let i = 0; i < seriesA.length; i++) if (seriesA[i] > m) m = seriesA[i];
                for (let i = 0; i < seriesB.length; i++) if (seriesB[i] > m) m = seriesB[i];
                top = m * 1.15;
            }

            if (seriesB && seriesB.length >= 2) drawSeries(ctx, seriesB, colorB, top, fillB);
            if (seriesA && seriesA.length >= 2) drawSeries(ctx, seriesA, colorA, top, fillA);
        }
    }

    component InfoRow: Item {
        id: infoItem
        property string icon: ""
        property string label: ""
        property string value: ""
        property string tip: ""

        Layout.fillWidth: true
        implicitHeight: infoRowLayout.implicitHeight

        RowLayout {
            id: infoRowLayout
            anchors.left: parent.left
            anchors.right: parent.right
            spacing: 7

            Text {
                text: infoItem.icon
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 12
                Layout.preferredWidth: 15
                horizontalAlignment: Text.AlignHCenter
            }

            Text {
                text: infoItem.label
                color: infoItem.value.length > 0 ? Theme.fgSurfaceVariant : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                elide: Text.ElideRight
                Layout.fillWidth: true
            }

            Text {
                visible: infoItem.value.length > 0
                text: infoItem.value
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.Medium
            }
        }

        HoverHandler { id: infoHover }

        Rectangle {
            visible: infoHover.hovered && infoItem.tip.length > 0
            anchors.right: parent.right
            anchors.bottom: parent.top
            anchors.bottomMargin: 6
            height: 22
            width: infoTipTxt.implicitWidth + 14
            radius: 8
            color: Theme.surfaceContainerHighest
            border.width: 1
            border.color: Theme.glassBorder
            z: 50

            Text {
                id: infoTipTxt
                anchors.centerIn: parent
                text: infoItem.tip
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Medium
            }
        }
    }

    // ── Row 1: CPU + Memory ──
    RowLayout {
        Layout.fillWidth: true
        spacing: 10

        MonitorCard {
            title: "CPU"
            Layout.fillWidth: true
            Layout.preferredWidth: 1

            SparkChart {
                seriesA: root.d.cpuHistory || []
                seriesB: root.d.hasCpuTemp ? (root.d.tempHistory || []) : []
                colorA: Theme.primary
                colorB: Theme.error
                maxValue: 105
                fillB: true
            }

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 12

                StatBadge {
                    icon: "󰓅"
                    text: Number(root.d.cpuPercent || 0) + "%"
                    color: Theme.primary
                    tip: "CPU Usage"
                }
                StatBadge {
                    visible: Boolean(root.d.hasCpuTemp)
                    icon: "󰈸"
                    text: Number(root.d.cpuTempC || 0) + "°C"
                    color: Theme.error
                    tip: "CPU Package Temp"
                }
            }
        }

        MonitorCard {
            title: "Memory"
            Layout.fillWidth: true
            Layout.preferredWidth: 1

            SparkChart {
                seriesA: root.d.memHistory || []
                colorA: Theme.primary
                maxValue: 100
            }

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 5
                Text { text: "󰍛"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 12 }
                Text {
                    text: Number(root.d.memUsedGiB || 0).toFixed(1) + " GiB · " + Number(root.d.memPercent || 0) + "%"
                    color: Theme.primary
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
            }
        }
    }

    // ── Row 2: GPU + Network ──
    RowLayout {
        Layout.fillWidth: true
        spacing: 10

        MonitorCard {
            title: "GPU"
            Layout.fillWidth: true
            Layout.preferredWidth: 1

            SparkChart {
                seriesA: root.d.gpuHistory || []
                seriesB: root.d.hasGpuTemp ? (root.d.gpuTempHistory || []) : []
                colorA: Theme.secondary
                colorB: Theme.error
                maxValue: 105
                fillB: true
            }

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 12

                RowLayout {
                    spacing: 4
                    Text { text: "󰢮"; color: Theme.secondary; font.family: Theme.fontMono; font.pixelSize: 12 }
                    Text {
                        text: root.d.hasGpu ? (Number(root.d.gpuPercent || 0) + "%") : "N/A"
                        color: Theme.secondary
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }
                RowLayout {
                    visible: Boolean(root.d.hasGpuTemp)
                    spacing: 4
                    Text { text: "󰈸"; color: Theme.error; font.family: Theme.fontMono; font.pixelSize: 12 }
                    Text {
                        text: Number(root.d.gpuTempC || 0) + "°C"
                        color: Theme.error
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }
            }
        }

        MonitorCard {
            title: "Network"
            Layout.fillWidth: true
            Layout.preferredWidth: 1

            SparkChart {
                seriesA: root.d.rxHistory || []
                seriesB: root.d.txHistory || []
                colorA: Theme.tertiary
                colorB: Theme.primary
                autoScale: true
                fillB: true
            }

            RowLayout {
                Layout.alignment: Qt.AlignHCenter
                spacing: 10

                RowLayout {
                    spacing: 3
                    Text { text: "󰇚"; color: Theme.tertiary; font.family: Theme.fontMono; font.pixelSize: 11 }
                    Text {
                        text: root.formatRate(root.d.netRxKBps)
                        color: Theme.tertiary
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.Medium
                    }
                }
                RowLayout {
                    spacing: 3
                    Text { text: "󰕒"; color: Theme.primary; font.family: Theme.fontMono; font.pixelSize: 11 }
                    Text {
                        text: root.formatRate(root.d.netTxKBps)
                        color: Theme.primary
                        font.family: Theme.fontSans
                        font.pixelSize: 10
                        font.weight: Font.Medium
                    }
                }
            }
        }
    }

    // ── Row 3: System + Resources ──
    RowLayout {
        Layout.fillWidth: true
        Layout.alignment: Qt.AlignTop
        spacing: 10

        MonitorCard {
            title: "System"
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            Layout.fillHeight: true

            InfoRow { icon: "󰌢"; label: String(root.d.osName || "Linux") }
            InfoRow { icon: "󰌽"; label: String(root.d.kernelVersion || "") }
            InfoRow { icon: "󰖲"; label: String(root.d.compositorName || "Wayland") }
            InfoRow { icon: "󰅐"; label: String(root.d.uptimeText || "") }
        }

        MonitorCard {
            title: "Resources"
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            Layout.fillHeight: true

            InfoRow { icon: "󰓅"; label: "CPU Load"; value: String(root.d.loadAvg || "0.00 / 0.00 / 0.00"); tip: "Load avg: 1m · 5m · 15m" }
            InfoRow {
                visible: Boolean(root.d.hasGpu)
                icon: "󰢮"
                label: "GPU Load"
                value: Number(root.d.gpuPercent || 0) + "%" + (root.d.hasGpuTemp ? (" · " + Number(root.d.gpuTempC || 0) + "°C") : "")
            }
            InfoRow { icon: "󰍛"; label: "RAM"; value: Number(root.d.memUsedGiB || 0).toFixed(1) + " / " + Number(root.d.memTotalGiB || 0).toFixed(1) + " GiB" }
            InfoRow { icon: "󰯍"; label: "Swap"; value: Number(root.d.swapUsedGiB || 0).toFixed(1) + " / " + Number(root.d.swapTotalGiB || 0).toFixed(1) + " GiB" }
            InfoRow { icon: "󰋊"; label: "/"; value: Number(root.d.diskUsedGB || 0).toFixed(1) + " / " + Number(root.d.diskTotalGB || 0).toFixed(1) + " GB (" + Number(root.d.diskPercent || 0) + "%)" }
        }
    }

    // ── Full-width Hardware card ──
    MonitorCard {
        Layout.fillWidth: true

        InfoRow { visible: String(root.d.gpuModel || "").length > 0; icon: "󰢮"; label: String(root.d.gpuModel || "") }
        InfoRow { icon: "󰓅"; label: String(root.d.cpuModel || "CPU") }
    }
}
