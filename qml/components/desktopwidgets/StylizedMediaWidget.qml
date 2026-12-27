import QtQuick
import QtQuick.Layouts
import "../../theme"

Item {
    id: widgetRoot
    property bool editMode: false
    property bool barsRevealed: true
    property bool cardVisible: true
    anchors.fill: parent

    readonly property var m: Core.media || ({})
    readonly property bool hasPlayer: Boolean(m.hasPlayer)
    readonly property bool isPlaying: Boolean(m.isPlaying)
    readonly property string titleText: String(m.title || "")
    readonly property string artistText: String(m.artist || "")
    readonly property real mediaProgress: Number(m.progress || 0)
    readonly property string artSource: m.localArtPath
        ? ("image://expressive/file/" + encodeURIComponent(String(m.localArtPath)))
        : ""
    readonly property string playerIconSource: {
        const de = String(m.desktopEntry || m.playerName || "");
        if (de.length > 0) return "image://expressive/app/" + encodeURIComponent(de);
        return "";
    }

    Image {
        anchors.fill: parent
        source: widgetRoot.artSource
        sourceSize.width: 680
        sourceSize.height: 348
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        visible: widgetRoot.artSource.length > 0 && status === Image.Ready
        smooth: true
    }

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: widgetRoot.artSource.length > 0 ? Qt.rgba(0.06, 0.05, 0.12, 0.42) : Theme.alpha(Theme.primaryContainer, 0.55) }
            GradientStop { position: 0.55; color: widgetRoot.artSource.length > 0 ? Qt.rgba(0.05, 0.04, 0.10, 0.62) : Theme.alpha(Theme.surfaceContainerHigh, 0.85) }
            GradientStop { position: 1.0; color: widgetRoot.artSource.length > 0 ? Qt.rgba(0.04, 0.03, 0.08, 0.84) : Theme.alpha(Theme.surfaceContainer, 0.96) }
        }
    }

    property var ripples: []

    function triggerRipple(ox, oy) {
        const pts = [];
        for (let i = 0; i < 40; i++) {
            pts.push({
                angle: Math.random() * Math.PI * 2,
                distFrac: 0.08 + Math.random() * 0.92,
                size: 0.7 + Math.random() * 0.9,
                phase: Math.random() * Math.PI * 2
            });
        }
        const next = ripples.slice(-3);
        next.push({
            originX: ox,
            originY: oy,
            startMs: Date.now(),
            sparkles: pts
        });
        ripples = next;
    }

    Loader {
        id: mcRippleLoader
        anchors.fill: parent
        active: widgetRoot.ripples.length > 0
        sourceComponent: Component {
            Canvas {
                id: mcRipple
                anchors.fill: parent
                readonly property real durationMs: 1450
                property real nowMs: Date.now()

                FrameAnimation {
                    running: widgetRoot.ripples.length > 0
                    onTriggered: {
                        const t = Date.now();
                        mcRipple.nowMs = t;
                        const alive = widgetRoot.ripples.filter(r => (t - r.startMs) < mcRipple.durationMs);
                        if (alive.length !== widgetRoot.ripples.length) {
                            widgetRoot.ripples = alive;
                        }
                        if (alive.length > 0) mcRipple.requestPaint();
                    }
                }

                Component.onCompleted: requestPaint()

                onPaint: {
                    const ctx = getContext("2d");
                    ctx.clearRect(0, 0, width, height);
                    const list = widgetRoot.ripples;
                    if (!list || list.length === 0) return;

                    const maxR = Math.hypot(width, height) * 1.22;
                    const c = Theme.primary;
                    const lr = Math.min(1, c.r * 0.45 + 0.55);
                    const lg = Math.min(1, c.g * 0.45 + 0.55);
                    const lb = Math.min(1, c.b * 0.45 + 0.55);

                    for (let k = 0; k < list.length; k++) {
                        const rp = list[k];
                        const raw = (nowMs - rp.startMs) / durationMs;
                        if (raw <= 0 || raw >= 1) continue;
                        // EaseOutQuad
                        const progress = 1.0 - (1.0 - raw) * (1.0 - raw);
                        const r = Math.max(20, maxR * progress);
                        const fadeIn = Math.min(1.0, progress / 0.14);
                        const fadeOut = Math.pow(1.0 - progress, 1.15);
                        const alpha = fadeIn * fadeOut;

                        const grad = ctx.createRadialGradient(rp.originX, rp.originY, 0, rp.originX, rp.originY, r);
                        grad.addColorStop(0.0, Qt.rgba(lr, lg, lb, 0.12 * alpha));
                        grad.addColorStop(0.32, Qt.rgba(lr, lg, lb, 0.24 * alpha));
                        grad.addColorStop(0.62, Qt.rgba(lr, lg, lb, 0.34 * alpha));
                        grad.addColorStop(0.82, Qt.rgba(1, 1, 1, 0.22 * alpha));
                        grad.addColorStop(1.0, "rgba(255, 255, 255, 0)");

                        ctx.fillStyle = grad;
                        ctx.beginPath();
                        ctx.arc(rp.originX, rp.originY, r, 0, Math.PI * 2);
                        ctx.fill();

                        const bandHalf = Math.max(48, maxR * 0.34);
                        const waveCenter = r * 0.68;
                        const sp = rp.sparkles;
                        for (let i = 0; i < sp.length; i++) {
                            const s = sp[i];
                            const d = s.distFrac * maxR;
                            const delta = Math.abs(d - waveCenter);
                            if (delta > bandHalf) continue;
                            const env = (1.0 - delta / bandHalf) * alpha;
                            const twinkle = 0.5 + 0.5 * Math.sin(progress * 14.0 + s.phase);
                            const a = Math.min(0.45, env * twinkle * 0.48);
                            if (a <= 0.015) continue;
                            ctx.fillStyle = Qt.rgba(1, 1, 1, a);
                            ctx.beginPath();
                            ctx.arc(rp.originX + Math.cos(s.angle) * d, rp.originY + Math.sin(s.angle) * d, s.size, 0, Math.PI * 2);
                            ctx.fill();
                        }
                    }
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Item {
                Layout.preferredWidth: 22
                Layout.preferredHeight: 22
                Image {
                    id: mcAppIcon
                    anchors.fill: parent
                    visible: widgetRoot.playerIconSource.length > 0 && status === Image.Ready
                    source: widgetRoot.playerIconSource
                    sourceSize.width: 44
                    sourceSize.height: 44
                    smooth: true
                    mipmap: true
                }
                Text {
                    anchors.centerIn: parent
                    visible: !mcAppIcon.visible
                    text: "󰎆"
                    color: "#FFFFFF"
                    font.family: Theme.fontMono
                    font.pixelSize: 16
                }
            }
            Item { Layout.fillWidth: true }
        }

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                Item {
                    Layout.fillWidth: true
                    implicitHeight: mcTitleRow.implicitHeight

                    RowLayout {
                        id: mcTitleRow
                        anchors.left: parent.left
                        anchors.right: parent.right
                        spacing: 5

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: widgetRoot.hasPlayer && widgetRoot.titleText.length > 0 ? widgetRoot.titleText : "Nothing playing"
                            color: "#FFFFFF"
                            font.family: Theme.fontSans
                            font.pixelSize: 14
                            font.weight: Font.Bold
                            font.underline: !widgetRoot.editMode && widgetRoot.hasPlayer && mcTitleM.containsMouse
                        }

                        Text {
                            visible: !widgetRoot.editMode && widgetRoot.hasPlayer && mcTitleM.containsMouse
                            text: "󰏌"
                            color: "#FFFFFF"
                            font.family: Theme.fontMono
                            font.pixelSize: 13
                        }
                    }

                    MouseArea {
                        id: mcTitleM
                        anchors.fill: parent
                        enabled: !widgetRoot.editMode && widgetRoot.hasPlayer
                        hoverEnabled: true
                        cursorShape: (!widgetRoot.editMode && widgetRoot.hasPlayer) ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: Core.dispatch("media.focusPlayer")
                    }
                }
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    visible: widgetRoot.hasPlayer && widgetRoot.artistText.length > 0
                    text: widgetRoot.artistText
                    color: Qt.rgba(1, 1, 1, 0.82)
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.Medium
                }
            }

            Rectangle {
                enabled: !widgetRoot.editMode
                Layout.preferredWidth: 44
                Layout.preferredHeight: 40
                radius: widgetRoot.isPlaying ? 12 : 20
                color: Theme.primary
                scale: mcPlayM.pressed ? 0.90 : (mcPlayM.containsMouse ? 1.05 : 1.0)
                Behavior on scale { SpringAnimation { spring: Motion.popSpring; damping: Motion.popDamping } }
                Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }

                Text {
                    anchors.centerIn: parent
                    text: widgetRoot.isPlaying ? "󰏤" : "󰐊"
                    color: Theme.fgPrimary
                    font.family: Theme.fontMono
                    font.pixelSize: 19
                }

                MouseArea {
                    id: mcPlayM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: mouse => {
                        const pt = mapToItem(widgetRoot, mouse.x, mouse.y);
                        widgetRoot.triggerRipple(pt.x, pt.y);
                        Core.dispatch("media.togglePlay");
                    }
                }
            }
        }

        Item { Layout.preferredHeight: 10 }

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            enabled: !widgetRoot.editMode

            Rectangle {
                Layout.preferredWidth: 26; Layout.preferredHeight: 26; radius: 13
                color: mcPrevM.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
                Text { anchors.centerIn: parent; text: "󰒮"; color: "#FFFFFF"; font.family: Theme.fontMono; font.pixelSize: 16 }
                MouseArea { id: mcPrevM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.previous") }
            }

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 22

                Canvas {
                    id: mcWave
                    anchors.fill: parent
                    property real progress: widgetRoot.barsRevealed ? widgetRoot.mediaProgress : 0.0
                    property real phase: 0
                    property real amp: widgetRoot.isPlaying ? 3.2 : 0.0
                    Behavior on progress { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.001 } }
                    Behavior on amp { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }

                    NumberAnimation on phase {
                        from: 0; to: Math.PI * 2; duration: 1500
                        loops: Animation.Infinite
                        running: widgetRoot.cardVisible && widgetRoot.visible && widgetRoot.isPlaying
                    }

                    onProgressChanged: requestPaint()
                    onPhaseChanged: requestPaint()
                    onAmpChanged: requestPaint()
                    onWidthChanged: requestPaint()

                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.clearRect(0, 0, width, height);
                        const cy = height / 2;
                        const pad = 4;
                        const span = Math.max(1, width - pad * 2);
                        const splitX = pad + span * Math.max(0, Math.min(1, progress));

                        if (splitX + 5 < width - pad) {
                            ctx.beginPath();
                            ctx.moveTo(Math.max(pad, splitX + 5), cy);
                            ctx.lineTo(width - pad, cy);
                            ctx.strokeStyle = Qt.rgba(1, 1, 1, 0.34);
                            ctx.lineWidth = 2.5;
                            ctx.lineCap = "round";
                            ctx.stroke();
                        }
                        if (splitX > pad + 2) {
                            ctx.beginPath();
                            const freq = 0.28;
                            for (let x = pad; x <= splitX - 4; x += 1.5) {
                                const y = cy + amp * Math.sin(x * freq - phase);
                                if (x === pad) ctx.moveTo(x, y);
                                else ctx.lineTo(x, y);
                            }
                            ctx.strokeStyle = "#FFFFFF";
                            ctx.lineWidth = 2.5;
                            ctx.lineCap = "round";
                            ctx.stroke();
                        }
                        ctx.fillStyle = "#FFFFFF";
                        ctx.beginPath();
                        ctx.roundedRect(splitX - 1.5, cy - 6.5, 3, 13, 1.5, 1.5);
                        ctx.fill();
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    function seekAt(mx) {
                        Core.dispatch("media.seek", { fraction: Math.max(0, Math.min(1, (mx - 4) / Math.max(1, width - 8))) });
                    }
                    onPressed: mouse => seekAt(mouse.x)
                    onPositionChanged: mouse => { if (pressed) seekAt(mouse.x); }
                }
            }

            Rectangle {
                Layout.preferredWidth: 26; Layout.preferredHeight: 26; radius: 13
                color: mcNextM.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
                Text { anchors.centerIn: parent; text: "󰒭"; color: "#FFFFFF"; font.family: Theme.fontMono; font.pixelSize: 16 }
                MouseArea { id: mcNextM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.next") }
            }
        }
    }
}
