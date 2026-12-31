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
    property string procSortBy: "cpu"
    property bool procSearchOpen: false
    property string procFilter: ""
    property var terminatedPids: ({})
    property int activeHoldCount: 0
    property bool procListPendingSync: false

    ListModel { id: procModel }

    Timer {
        id: filterDebounceTimer
        interval: 150
        onTriggered: {
            Core.dispatch("sysmon.setFilter", { filter: root.procFilter });
        }
    }

    function formatRate(kbps) {
        const v = Number(kbps || 0);
        if (v >= 1024) return (v / 1024).toFixed(1) + " MB/s";
        return v.toFixed(1) + " kB/s";
    }

    function formatMemMiB(mib) {
        const v = Number(mib || 0);
        if (v >= 1024) return (v / 1024).toFixed(1) + " GiB";
        return v.toFixed(0) + " MiB";
    }

    function markTerminated(pid) {
        const next = Object.assign({}, terminatedPids);
        next[String(pid)] = Date.now();
        terminatedPids = next;
    }

    function wasTerminatedRecently(pid) {
        const ts = terminatedPids[String(pid)];
        return ts !== undefined && (Date.now() - ts) < 8000;
    }

    readonly property bool freezeProcReorder: procListHover.hovered || root.activeHoldCount > 0

    onFreezeProcReorderChanged: {
        if (!freezeProcReorder && procListPendingSync) {
            procListPendingSync = false;
            syncProcModel();
        }
    }
    onDChanged: syncProcModel()
    onProcSortByChanged: syncProcModel()
    onProcFilterChanged: filterDebounceTimer.restart()
    Component.onCompleted: syncProcModel()

    function syncProcModel() {
        const raw = (d && d.processes && d.processes.length !== undefined) ? d.processes : [];
        const sorted = [];
        for (let i = 0; i < raw.length; i++) {
            const p = raw[i];
            if (!p) continue;
            sorted.push({
                pid: Number(p.pid || 0),
                startTime: Number(p.startTime || 0),
                name: String(p.name || "process"),
                cpuPercent: Number(p.cpuPercent || 0),
                memMib: Number(p.memMib || 0),
                canKill: Boolean(p.canKill)
            });
        }
        sorted.sort(function(a, b) {
            if (procSortBy === "mem") {
                const dm = b.memMib - a.memMib;
                if (Math.abs(dm) > 0.01) return dm;
                return b.cpuPercent - a.cpuPercent;
            }
            const dc = b.cpuPercent - a.cpuPercent;
            if (Math.abs(dc) > 0.01) return dc;
            return b.memMib - a.memMib;
        });

        const byKey = {};
        for (let i = 0; i < sorted.length; i++) {
            const p = sorted[i];
            byKey[p.pid + ":" + p.startTime] = p;
        }

        // Freeze structural reorder/removal while hovered or holding Kill to avoid misclicks.
        if (freezeProcReorder && procModel.count > 0) {
            for (let i = 0; i < procModel.count; i++) {
                const row = procModel.get(i);
                const upd = byKey[row.pid + ":" + row.startTime];
                if (upd) {
                    procModel.setProperty(i, "cpuPercent", upd.cpuPercent);
                    procModel.setProperty(i, "memMib", upd.memMib);
                    procModel.setProperty(i, "canKill", upd.canKill);
                    procModel.setProperty(i, "name", upd.name);
                }
            }
            procListPendingSync = true;
            return;
        }

        // In-place reconciliation preserving existing delegates for unchanged (pid, startTime).
        for (let i = procModel.count - 1; i >= 0; i--) {
            const row = procModel.get(i);
            if (!byKey[row.pid + ":" + row.startTime]) {
                procModel.remove(i);
            }
        }
        for (let target = 0; target < sorted.length; target++) {
            const item = sorted[target];
            const key = item.pid + ":" + item.startTime;
            let cur = -1;
            for (let j = target; j < procModel.count; j++) {
                const r = procModel.get(j);
                if ((r.pid + ":" + r.startTime) === key) {
                    cur = j;
                    break;
                }
            }
            if (cur === -1) {
                procModel.insert(target, item);
            } else {
                if (cur !== target) {
                    procModel.move(cur, target, 1);
                }
                procModel.setProperty(target, "name", item.name);
                procModel.setProperty(target, "cpuPercent", item.cpuPercent);
                procModel.setProperty(target, "memMib", item.memMib);
                procModel.setProperty(target, "canKill", item.canKill);
            }
        }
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

                StatBadge {
                    icon: "󰢮"
                    text: root.d.hasGpu ? (Number(root.d.gpuPercent || 0) + "%") : "N/A"
                    color: Theme.secondary
                    tip: "GPU Usage"
                }
                StatBadge {
                    visible: Boolean(root.d.hasGpuTemp)
                    icon: "󰈸"
                    text: Number(root.d.gpuTempC || 0) + "°C"
                    color: Theme.error
                    tip: "GPU Temp"
                }
                StatBadge {
                    visible: Boolean(root.d.hasGpuVram)
                    icon: "󰍛"
                    text: Number(root.d.gpuVramUsedGiB || 0).toFixed(1) + "G"
                    color: Theme.tertiary
                    tip: "VRAM: " + Number(root.d.gpuVramUsedGiB || 0).toFixed(1) + " / " + Number(root.d.gpuVramTotalGiB || 0).toFixed(1) + " GiB (" + Number(root.d.gpuVramPercent || 0) + "%)"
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
            InfoRow {
                visible: Boolean(root.d.hasGpuVram)
                icon: "󰍛"
                label: "VRAM"
                value: Number(root.d.gpuVramUsedGiB || 0).toFixed(1) + " / " + Number(root.d.gpuVramTotalGiB || 0).toFixed(1) + " GiB"
                tip: Number(root.d.gpuVramPercent || 0) + "% used"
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

    // ── Top Processes card with End (SIGTERM) & Hold/Second-click Force Kill (SIGKILL) ──
    MonitorCard {
        Layout.fillWidth: true

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                text: "Processes"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
            }

            Text {
                text: procModel.count > 0 ? ("· " + procModel.count) : ""
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 10
                visible: text.length > 0
            }

            Item { Layout.fillWidth: true }

            // Compact filter toggle pill
            Rectangle {
                Layout.preferredWidth: 24
                Layout.preferredHeight: 24
                radius: 12
                color: root.procSearchOpen
                    ? Theme.primaryContainer
                    : (filterToggleM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                border.width: root.procSearchOpen ? 1 : 0
                border.color: Theme.primary

                Text {
                    anchors.centerIn: parent
                    text: "󰍉"
                    color: root.procSearchOpen ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                }

                MouseArea {
                    id: filterToggleM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        Core.playSound("settingsButton", 0);
                        root.procSearchOpen = !root.procSearchOpen;
                        if (root.procSearchOpen) {
                            Qt.callLater(() => procFilterInput.forceActiveFocus());
                        } else {
                            root.procFilter = "";
                        }
                    }
                }
            }

            // Segmented CPU / RAM sort toggle
            Rectangle {
                Layout.preferredHeight: 24
                Layout.preferredWidth: sortRow.implicitWidth + 6
                radius: 12
                color: Theme.surfaceContainerHigh
                border.width: 1
                border.color: Theme.alpha(Theme.outlineVariant, 0.35)

                RowLayout {
                    id: sortRow
                    anchors.centerIn: parent
                    spacing: 2

                    Repeater {
                        model: [
                            { id: "cpu", label: "CPU" },
                            { id: "mem", label: "RAM" }
                        ]
                        delegate: Rectangle {
                            required property var modelData
                            readonly property bool active: root.procSortBy === modelData.id
                            Layout.preferredHeight: 20
                            Layout.preferredWidth: sortLbl.implicitWidth + 14
                            radius: 10
                            color: active ? Theme.primary : "transparent"
                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                            Text {
                                id: sortLbl
                                anchors.centerIn: parent
                                text: parent.modelData.label
                                color: parent.active ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: parent.active ? Font.DemiBold : Font.Medium
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    Core.playSound("settingsButton", 0);
                                    root.procSortBy = parent.modelData.id;
                                }
                            }
                        }
                    }
                }
            }
        }

        // Collapsible lightweight filter bar
        Rectangle {
            visible: root.procSearchOpen
            Layout.fillWidth: true
            Layout.preferredHeight: 28
            radius: 14
            color: Theme.surfaceContainerHigh
            border.width: 1
            border.color: procFilterInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 8
                spacing: 6

                Text {
                    text: "󰍉"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                }

                TextInput {
                    id: procFilterInput
                    Layout.fillWidth: true
                    color: Theme.fgSurface
                    selectionColor: Theme.primaryContainer
                    selectedTextColor: Theme.fgPrimaryContainer
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    clip: true
                    text: root.procFilter
                    onTextChanged: root.procFilter = text

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: procFilterInput.text.length === 0
                        text: "Filter by name or PID…"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        opacity: 0.7
                    }
                }

                Text {
                    visible: root.procFilter.length > 0
                    text: "✕"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    MouseArea {
                        anchors.fill: parent
                        anchors.margins: -4
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            root.procFilter = "";
                            procFilterInput.text = "";
                        }
                    }
                }
            }
        }

        // Scrollable compact process list
        Flickable {
            id: procFlick
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(220, Math.max(40, procCol.implicitHeight))
            contentWidth: width
            contentHeight: procCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            HoverHandler { id: procListHover }

            ColumnLayout {
                id: procCol
                width: procFlick.width
                spacing: 4

                Text {
                    visible: procModel.count === 0
                    Layout.fillWidth: true
                    Layout.topMargin: 8
                    Layout.bottomMargin: 8
                    horizontalAlignment: Text.AlignHCenter
                    text: root.procFilter.trim().length > 0 ? "No matching processes" : "Sampling processes…"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    opacity: 0.75
                }

                Repeater {
                    model: procModel
                    delegate: Rectangle {
                        id: procRow
                        required property int pid
                        required property real startTime
                        required property string name
                        required property real cpuPercent
                        required property real memMib
                        required property bool canKill
                        readonly property string procName: name
                        readonly property real cpuPct: cpuPercent
                        readonly property bool forceReady: root.wasTerminatedRecently(pid)
                        property real holdProgress: 0.0
                        property bool holdFired: false
                        property bool holding: false

                        Component.onDestruction: {
                            if (holding) {
                                holding = false;
                                root.activeHoldCount = Math.max(0, root.activeHoldCount - 1);
                            }
                        }

                        Layout.fillWidth: true
                        Layout.preferredHeight: 28
                        radius: 9
                        color: rowHover.hovered ? Theme.alpha(Theme.surfaceContainerHigh, 0.9) : Theme.alpha(Theme.surfaceContainerHigh, 0.42)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        HoverHandler { id: rowHover }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 9
                            anchors.rightMargin: 6
                            spacing: 8

                            Text {
                                text: procRow.procName
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.Medium
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }

                            Text {
                                text: "#" + procRow.pid
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 9
                                opacity: rowHover.hovered ? 0.9 : 0.55
                            }

                            Text {
                                text: procRow.cpuPct.toFixed(1) + "%"
                                color: procRow.cpuPct >= 15 ? Theme.error : (procRow.cpuPct >= 5 ? Theme.primary : Theme.fgSurfaceVariant)
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                font.weight: procRow.cpuPct >= 5 ? Font.DemiBold : Font.Normal
                                Layout.minimumWidth: 42
                                horizontalAlignment: Text.AlignRight
                            }

                            Text {
                                text: root.formatMemMiB(procRow.memMib)
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                Layout.minimumWidth: 54
                                horizontalAlignment: Text.AlignRight
                            }

                            // End (click = SIGTERM) / Force Kill (hold 700ms or click again = SIGKILL)
                            Rectangle {
                                id: killBtn
                                Layout.preferredWidth: 42
                                Layout.preferredHeight: 20
                                radius: 10
                                visible: procRow.canKill
                                clip: true
                                color: procRow.forceReady
                                    ? Theme.error
                                    : (killM.containsMouse ? Theme.alpha(Theme.error, 0.22) : Theme.surfaceContainerHighest)
                                border.width: 1
                                border.color: (procRow.forceReady || killM.containsMouse) ? Theme.error : Theme.alpha(Theme.outlineVariant, 0.4)

                                // Hold-to-force-kill progress fill
                                Rectangle {
                                    anchors.left: parent.left
                                    anchors.top: parent.top
                                    anchors.bottom: parent.bottom
                                    width: parent.width * procRow.holdProgress
                                    color: Theme.error
                                    opacity: procRow.holdProgress > 0 ? 0.9 : 0.0
                                }

                                Text {
                                    anchors.centerIn: parent
                                    text: (procRow.forceReady || procRow.holdProgress > 0.05) ? "Kill" : "End"
                                    color: (procRow.forceReady || procRow.holdProgress > 0.5)
                                        ? Theme.fgError
                                        : (killM.containsMouse ? Theme.error : Theme.fgSurface)
                                    font.family: Theme.fontSans
                                    font.pixelSize: 9
                                    font.weight: Font.DemiBold
                                }

                                NumberAnimation {
                                    id: holdAnim
                                    target: procRow
                                    property: "holdProgress"
                                    from: 0.0
                                    to: 1.0
                                    duration: 650
                                    onFinished: {
                                        if (killM.pressed) {
                                            procRow.holdFired = true;
                                            Core.playSound("tileClick", 0);
                                            Core.dispatch("sysmon.killProcess", { pid: procRow.pid, startTime: procRow.startTime, force: true });
                                        }
                                    }
                                }

                                MouseArea {
                                    id: killM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onEntered: Core.playSound("hover", 0)
                                    onPressed: {
                                        procRow.holdFired = false;
                                        if (!procRow.holding) {
                                            procRow.holding = true;
                                            root.activeHoldCount += 1;
                                        }
                                        if (!procRow.forceReady) {
                                            procRow.holdProgress = 0.0;
                                            holdAnim.restart();
                                        }
                                    }
                                    onReleased: {
                                        holdAnim.stop();
                                        procRow.holdProgress = 0.0;
                                        if (procRow.holding) {
                                            procRow.holding = false;
                                            root.activeHoldCount = Math.max(0, root.activeHoldCount - 1);
                                        }
                                    }
                                    onCanceled: {
                                        holdAnim.stop();
                                        procRow.holdProgress = 0.0;
                                        if (procRow.holding) {
                                            procRow.holding = false;
                                            root.activeHoldCount = Math.max(0, root.activeHoldCount - 1);
                                        }
                                    }
                                    onClicked: {
                                        if (procRow.holdFired) {
                                            procRow.holdFired = false;
                                            return;
                                        }
                                        Core.playSound("settingsButton", 0);
                                        if (procRow.forceReady) {
                                            Core.dispatch("sysmon.killProcess", { pid: procRow.pid, startTime: procRow.startTime, force: true });
                                        } else {
                                            root.markTerminated(procRow.pid);
                                            Core.dispatch("sysmon.killProcess", { pid: procRow.pid, startTime: procRow.startTime, force: false });
                                        }
                                    }
                                }
                            }

                            // Subtle protected placeholder to keep columns aligned
                            Item {
                                visible: !procRow.canKill
                                Layout.preferredWidth: 42
                                Layout.preferredHeight: 20
                                Text {
                                    anchors.centerIn: parent
                                    text: "󰌾"
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                    opacity: 0.45
                                }
                            }
                        }
                    }
                }
            }
        }

        Text {
            Layout.fillWidth: true
            text: "Click End (SIGTERM) · Hold or click Kill again to force kill (SIGKILL)"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 9
            opacity: 0.72
        }
    }
}
