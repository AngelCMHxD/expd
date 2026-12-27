import QtQuick
import QtQuick.Layouts
import ".."
import "../../theme"

Item {
    id: root
    property bool active: false
    property bool playerMenuOpen: false
    signal requestClose()
    signal openAudioMixer()

    readonly property var m: Core.media || ({})
    readonly property bool hasPlayer: Boolean(m.hasPlayer)
    readonly property bool isPlaying: Boolean(m.isPlaying)
    readonly property string artSrc: m.localArtPath
        ? ("image://expressive/file/" + encodeURIComponent(String(m.localArtPath)))
        : ""
    readonly property string playerIconSrc: {
        const de = String(m.desktopEntry || m.playerName || "");
        return de.length > 0 ? ("image://expressive/app/" + encodeURIComponent(de)) : "";
    }

    onActiveChanged: {
        if (!active) playerMenuOpen = false;
    }

    // Rounded-corner clipped backdrop (album art + tonal scrim + multi-wave sparkle ripple)
    ClippingRect {
        anchors.fill: parent
        radius: Theme.radiusExtraLarge
        color: "transparent"

        // Full-bleed album art backdrop (scaled to card size via ImageProvider)
        Image {
            anchors.fill: parent
            source: root.artSrc
            sourceSize.width: 400
            sourceSize.height: 200
            fillMode: Image.PreserveAspectCrop
            visible: root.artSrc.length > 0
            smooth: true
        }

        // Rich tonal scrim for crisp legibility over cover art
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: root.artSrc.length > 0 ? Qt.rgba(0.06, 0.05, 0.12, 0.42) : Theme.alpha(Theme.primaryContainer, 0.55) }
                GradientStop { position: 0.55; color: root.artSrc.length > 0 ? Qt.rgba(0.05, 0.04, 0.10, 0.62) : Theme.alpha(Theme.surfaceContainerHigh, 0.85) }
                GradientStop { position: 1.0; color: root.artSrc.length > 0 ? Qt.rgba(0.04, 0.03, 0.08, 0.82) : Theme.alpha(Theme.surfaceContainer, 0.96) }
            }
        }

        // Multi-wave Android 17 Play/Pause Sparkle Ripple (rapid presses layer concurrent waves!)
        Canvas {
            id: rippleCanvas
            anchors.fill: parent
            property var waves: []
            visible: waves.length > 0

        function trigger(ox, oy) {
            const pts = [];
            for (let i = 0; i < 48; i++) {
                pts.push({
                    angle: Math.random() * Math.PI * 2,
                    distFrac: 0.08 + Math.random() * 0.92,
                    size: 0.7 + Math.random() * 0.9,
                    phase: Math.random() * Math.PI * 2
                });
            }
            const next = waves.slice();
            next.push({ ox: ox, oy: oy, startMs: Date.now(), sparkles: pts });
            waves = next;
            waveTick.start();
            requestPaint();
        }

        Timer {
            id: waveTick
            interval: 16
            repeat: true
            running: rippleCanvas.waves.length > 0
            onTriggered: {
                const now = Date.now();
                const alive = [];
                for (let i = 0; i < rippleCanvas.waves.length; i++) {
                    if (now - rippleCanvas.waves[i].startMs < 1450) {
                        alive.push(rippleCanvas.waves[i]);
                    }
                }
                rippleCanvas.waves = alive;
                rippleCanvas.requestPaint();
            }
        }

        onPaint: {
            const ctx = getContext("2d");
            ctx.clearRect(0, 0, width, height);
            const now = Date.now();
            const maxR = Math.hypot(width, height) * 1.22;
            const c = Theme.primary;
            const lr = Math.min(1, c.r * 0.45 + 0.55);
            const lg = Math.min(1, c.g * 0.45 + 0.55);
            const lb = Math.min(1, c.b * 0.45 + 0.55);

            for (let wIdx = 0; wIdx < waves.length; wIdx++) {
                const w = waves[wIdx];
                const rawP = Math.min(1.0, (now - w.startMs) / 1450.0);
                // OutQuad easing
                const p = 1.0 - (1.0 - rawP) * (1.0 - rawP);
                if (p <= 0 || p >= 1) continue;

                const r = Math.max(24, maxR * p);
                const fadeIn = Math.min(1.0, p / 0.14);
                const fadeOut = Math.pow(1.0 - p, 1.15);
                const alpha = fadeIn * fadeOut;

                const grad = ctx.createRadialGradient(w.ox, w.oy, 0, w.ox, w.oy, r);
                grad.addColorStop(0.0, Qt.rgba(lr, lg, lb, 0.12 * alpha));
                grad.addColorStop(0.32, Qt.rgba(lr, lg, lb, 0.24 * alpha));
                grad.addColorStop(0.62, Qt.rgba(lr, lg, lb, 0.34 * alpha));
                grad.addColorStop(0.82, Qt.rgba(1, 1, 1, 0.22 * alpha));
                grad.addColorStop(1.0, "rgba(255, 255, 255, 0)");

                ctx.fillStyle = grad;
                ctx.beginPath();
                ctx.arc(w.ox, w.oy, r, 0, Math.PI * 2);
                ctx.fill();

                const bandHalf = Math.max(55, maxR * 0.34);
                const waveCenter = r * 0.68;
                for (let i = 0; i < w.sparkles.length; i++) {
                    const s = w.sparkles[i];
                    const d = s.distFrac * maxR;
                    const delta = Math.abs(d - waveCenter);
                    if (delta > bandHalf) continue;
                    const env = (1.0 - delta / bandHalf) * alpha;
                    const twinkle = 0.5 + 0.5 * Math.sin(p * 14.0 + s.phase);
                    const a = Math.min(0.45, env * twinkle * 0.48);
                    if (a <= 0.015) continue;
                    ctx.fillStyle = Qt.rgba(1, 1, 1, a);
                    ctx.beginPath();
                    ctx.arc(w.ox + Math.cos(s.angle) * d, w.oy + Math.sin(s.angle) * d, s.size, 0, Math.PI * 2);
                    ctx.fill();
                }
            }
        }
        }
    }

    MouseArea {
        anchors.fill: parent
        onClicked: root.playerMenuOpen = false
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 18
        anchors.rightMargin: 18
        anchors.topMargin: 16
        anchors.bottomMargin: 14
        spacing: 0

        // Top row: Player selector + Output mixer pill
        RowLayout {
            Layout.fillWidth: true

            Rectangle {
                Layout.preferredHeight: 30
                Layout.preferredWidth: playerBtnRow.implicitWidth + 12
                radius: 15
                color: root.playerMenuOpen
                    ? Qt.rgba(1, 1, 1, 0.24)
                    : (playerBtnM.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : Qt.rgba(0, 0, 0, 0.22))
                border.width: 1
                border.color: root.playerMenuOpen ? Qt.rgba(1, 1, 1, 0.45) : Qt.rgba(1, 1, 1, 0.18)
                scale: playerBtnM.pressed ? 0.92 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                RowLayout {
                    id: playerBtnRow
                    anchors.centerIn: parent
                    spacing: 4

                    Item {
                        Layout.preferredWidth: 20
                        Layout.preferredHeight: 20

                        Image {
                            id: appIconImg
                            anchors.fill: parent
                            visible: root.playerIconSrc.length > 0 && status === Image.Ready
                            source: root.playerIconSrc
                            sourceSize.width: 40
                            sourceSize.height: 40
                            smooth: true
                            mipmap: true
                        }
                        Text {
                            anchors.centerIn: parent
                            visible: !appIconImg.visible
                            text: "󰎆"
                            color: "#FFFFFF"
                            font.family: Theme.fontMono
                            font.pixelSize: 16
                        }
                    }

                    Text {
                        text: root.playerMenuOpen ? "󰅃" : "󰅀"
                        color: Qt.rgba(1, 1, 1, 0.82)
                        font.family: Theme.fontMono
                        font.pixelSize: 12
                    }
                }

                MouseArea {
                    id: playerBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.playerMenuOpen = !root.playerMenuOpen
                }
            }

            Item { Layout.fillWidth: true }

            Rectangle {
                Layout.preferredWidth: 42
                Layout.preferredHeight: 30
                radius: 15
                color: outM.containsMouse ? Qt.rgba(1, 1, 1, 0.18) : Qt.rgba(0, 0, 0, 0.24)
                border.width: 1.2
                border.color: Qt.rgba(1, 1, 1, 0.48)
                scale: outM.pressed ? 0.92 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: "󰕾"
                    color: "#FFFFFF"
                    font.family: Theme.fontMono
                    font.pixelSize: 15
                }

                MouseArea {
                    id: outM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.openAudioMixer()
                }
            }
        }

        Item { Layout.fillHeight: true }

        // Middle row: Track title & artist + morphing Play/Pause squircle-pill
        RowLayout {
            Layout.fillWidth: true
            spacing: 14

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3

                Item {
                    Layout.fillWidth: true
                    implicitHeight: shadeTitleRow.implicitHeight

                    RowLayout {
                        id: shadeTitleRow
                        anchors.left: parent.left
                        anchors.right: parent.right
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: String(root.m.title || "No media playing")
                            color: "#FFFFFF"
                            font.family: Theme.fontSans
                            font.pixelSize: 16
                            font.weight: Font.Bold
                            font.underline: root.hasPlayer && shadeTitleM.containsMouse
                        }

                        Text {
                            visible: root.hasPlayer && shadeTitleM.containsMouse
                            text: "󰏌"
                            color: "#FFFFFF"
                            font.family: Theme.fontMono
                            font.pixelSize: 14
                        }
                    }

                    MouseArea {
                        id: shadeTitleM
                        anchors.fill: parent
                        enabled: root.hasPlayer
                        hoverEnabled: true
                        cursorShape: root.hasPlayer ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onClicked: {
                            root.requestClose();
                            Core.dispatch("media.focusPlayer");
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    visible: String(root.m.artist || "").length > 0
                    elide: Text.ElideRight
                    text: String(root.m.artist || "")
                    color: Qt.rgba(1, 1, 1, 0.84)
                    font.family: Theme.fontSans
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
            }

            Rectangle {
                id: playBtn
                Layout.preferredWidth: 64
                Layout.preferredHeight: 50
                radius: root.isPlaying ? 18 : 25
                color: "#FFFFFF"

                scale: playBtnM.pressed ? 0.90 : (playBtnM.containsMouse ? 1.05 : 1.0)
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }

                Text {
                    anchors.centerIn: parent
                    text: root.isPlaying ? "󰏤" : "󰐊"
                    color: "#1B1630"
                    font.family: Theme.fontMono
                    font.pixelSize: 22
                }

                MouseArea {
                    id: playBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const pt = playBtn.mapToItem(root, playBtn.width / 2, playBtn.height / 2);
                        rippleCanvas.trigger(pt.x, pt.y);
                        Core.dispatch("media.togglePlay");
                    }
                }
            }
        }

        Item { Layout.preferredHeight: 14 }

        // Bottom row: Prev + Android 17 Squiggly Seek Bar + Next
        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            Rectangle {
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                radius: 15
                color: prevBtnM.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
                Text { anchors.centerIn: parent; text: "󰒮"; color: "#FFFFFF"; font.family: Theme.fontMono; font.pixelSize: 18 }
                MouseArea { id: prevBtnM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.prev") }
            }

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 24

                Canvas {
                    id: seekCanvas
                    anchors.fill: parent

                    property real phase: 0
                    property real amp: root.isPlaying ? 2.4 : 0.0
                    property real progress: Number(root.m.progress || 0)

                    Behavior on amp { NumberAnimation { duration: 240; easing.type: Easing.InOutCubic } }
                    Behavior on progress {
                        enabled: !seekDrag.pressed
                        NumberAnimation { duration: 280; easing.type: Easing.OutCubic }
                    }

                    onPhaseChanged: requestPaint()
                    onAmpChanged: requestPaint()
                    onProgressChanged: requestPaint()
                    onWidthChanged: requestPaint()

                    NumberAnimation on phase {
                        from: 0
                        to: Math.PI * 2
                        duration: 1400
                        loops: Animation.Infinite
                        running: root.isPlaying && root.active
                    }

                    onPaint: {
                        const ctx = getContext("2d");
                        ctx.clearRect(0, 0, width, height);
                        const cy = height / 2;
                        const pad = 4;
                        const usable = Math.max(1, width - pad * 2);
                        const splitX = pad + usable * progress;

                        if (splitX + 6 < width - pad) {
                            ctx.beginPath();
                            ctx.moveTo(splitX + 6, cy);
                            ctx.lineTo(width - pad, cy);
                            ctx.strokeStyle = "rgba(255, 255, 255, 0.34)";
                            ctx.lineWidth = 3;
                            ctx.lineCap = "round";
                            ctx.stroke();
                        }

                        if (splitX > pad + 2) {
                            ctx.beginPath();
                            const freq = 0.28;
                            for (let x = pad; x <= splitX - 5; x += 1.5) {
                                const y = cy + amp * Math.sin(x * freq - phase);
                                if (x === pad) ctx.moveTo(x, y);
                                else ctx.lineTo(x, y);
                            }
                            ctx.strokeStyle = "#FFFFFF";
                            ctx.lineWidth = 3;
                            ctx.lineCap = "round";
                            ctx.stroke();
                        }

                        ctx.fillStyle = "#FFFFFF";
                        ctx.beginPath();
                        ctx.roundedRect(splitX - 2, cy - 8, 4, 16, 2, 2);
                        ctx.fill();
                    }
                }

                MouseArea {
                    id: seekDrag
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    function seekAt(mx) {
                        const frac = Math.max(0, Math.min(1, (mx - 4) / Math.max(1, width - 8)));
                        Core.dispatch("media.seek", { fraction: frac });
                    }
                    onPressed: mouse => seekAt(mouse.x)
                    onPositionChanged: mouse => { if (pressed) seekAt(mouse.x); }
                }
            }

            Rectangle {
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                radius: 15
                color: nextBtnM.containsMouse ? Qt.rgba(1, 1, 1, 0.16) : "transparent"
                Text { anchors.centerIn: parent; text: "󰒭"; color: "#FFFFFF"; font.family: Theme.fontMono; font.pixelSize: 18 }
                MouseArea { id: nextBtnM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Core.dispatch("media.next") }
            }
        }
    }

    // Player selector dropdown
    Rectangle {
        visible: opacity > 0.01
        opacity: root.playerMenuOpen ? 1.0 : 0.0
        scale: root.playerMenuOpen ? 1.0 : 0.92
        transformOrigin: Item.TopLeft
        anchors.left: parent.left
        anchors.leftMargin: 18
        anchors.top: parent.top
        anchors.topMargin: 50
        width: 248
        height: Math.min(132, playerListCol.implicitHeight + 12)
        radius: Theme.radiusMedium
        color: Theme.alpha(Theme.surfaceContainerHigh, 0.96)
        border.width: 1
        border.color: Theme.glassBorder
        clip: true
        z: 30

        Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutQuad } }
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

        MouseArea { anchors.fill: parent }

        Flickable {
            anchors.fill: parent
            anchors.margins: 6
            contentHeight: playerListCol.implicitHeight
            clip: true

            ColumnLayout {
                id: playerListCol
                width: parent.width
                spacing: 4

                Repeater {
                    model: (root.m && root.m.players) ? root.m.players : []
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool isSelected: String(modelData.busName || "") === String(root.m.busName || "")
                        Layout.fillWidth: true
                        Layout.preferredHeight: 38
                        radius: Theme.radiusSmall
                        color: isSelected
                            ? Theme.alpha(Theme.primaryContainer, 0.85)
                            : (pRowM.containsMouse ? Theme.surfaceContainerHighest : "transparent")

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            spacing: 8

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 0
                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: modelData.playerName || modelData.desktopEntry || "Player"
                                    color: isSelected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 11
                                    font.weight: Font.DemiBold
                                }
                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: modelData.title || (modelData.isPlaying ? "Playing" : "Paused")
                                    color: isSelected ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                }
                            }

                            Text {
                                visible: isSelected
                                text: "󰄬"
                                color: Theme.primary
                                font.family: Theme.fontMono
                                font.pixelSize: 14
                            }
                        }

                        MouseArea {
                            id: pRowM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                Core.dispatch("media.selectPlayer", { busName: modelData.busName });
                                root.playerMenuOpen = false;
                            }
                        }
                    }
                }
            }
        }
    }
}
