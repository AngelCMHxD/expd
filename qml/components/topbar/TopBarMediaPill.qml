import QtQuick
import QtQuick.Layouts
import "../../theme"
import ".."

Rectangle {
    id: mediaPill
    required property var barWin

    readonly property var cfg: Core.config || ({})
    readonly property var m: Core.media || ({})
    readonly property bool isPlaying: Boolean(m.isPlaying)
    readonly property bool alwaysShow: Boolean(cfg.mediaAlwaysShow)
    readonly property bool showArtist: Boolean(cfg.mediaShowArtist)
    readonly property string artistText: String(m.artist || "")
    readonly property string rawTitle: String(m.title || "")
    readonly property bool hasMedia: Boolean(m.hasPlayer) && rawTitle.length > 0
    readonly property string titleText: hasMedia
        ? ((showArtist && artistText.length > 0) ? (artistText + " – " + rawTitle) : rawTitle)
        : "No media"
    readonly property int mediaMaxWidth: cfg.mediaMaxWidth !== undefined ? Number(cfg.mediaMaxWidth) : 184
    readonly property bool showPlayControls: cfg.mediaShowPlayControls !== undefined ? Boolean(cfg.mediaShowPlayControls) : true
    readonly property bool dynamicColor: cfg.mediaDynamicColor !== undefined ? Boolean(cfg.mediaDynamicColor) : true
    readonly property bool rightClickVolume: Boolean(cfg.mediaRightClickVolume)
    readonly property real pillOpacity: cfg.barPillOpacity !== undefined ? Number(cfg.barPillOpacity) : 1.0
    readonly property int pillRadius: (cfg.barPillRadius !== undefined && Number(cfg.barPillRadius) >= 0) ? Number(cfg.barPillRadius) : 12
    readonly property int pillBorderWidth: cfg.barPillBorderWidth !== undefined ? Number(cfg.barPillBorderWidth) : 1
    readonly property string playerIconSource: {
        const de = String(m.desktopEntry || m.playerName || "");
        if (de.length > 0) return "image://expressive/app/" + encodeURIComponent(de);
        if (m.localArtPath) return "image://expressive/file/" + encodeURIComponent(String(m.localArtPath));
        return "";
    }
    readonly property bool mediaOpen: barWin.activeOverlay === "media" || barWin.activeOverlay === "mediaVolume"
    readonly property bool activePlayShift: dynamicColor && isPlaying
    readonly property bool isBright: mediaOpen || activePlayShift
    readonly property bool showPlayBtn: hasMedia && showPlayControls && (mediaPillM.containsMouse || mediaPlayM.containsMouse)
    readonly property bool vizEnabled: cfg.visualizerEnabled !== undefined
        ? Boolean(cfg.visualizerEnabled)
        : true

    readonly property bool shown: hasMedia || alwaysShow
    readonly property bool barShown: opacity > 0.01 || Layout.preferredWidth > 1
    visible: barShown
    opacity: shown ? 1.0 : 0.0
    Layout.preferredHeight: 24
    Layout.preferredWidth: shown ? Math.min(mediaMaxWidth, mediaPillRow.implicitWidth + 14) : 0
    radius: pillRadius
    color: mediaOpen
        ? Theme.primary
        : barWin.pillBgColor(
            "media",
            Theme.alpha(activePlayShift ? Theme.primaryContainer : Theme.surfaceContainerLow, pillOpacity),
            "filled"
        )
    border.width: mediaOpen ? 1 : barWin.pillBorderWidth("media", "filled")
    border.color: mediaOpen
        ? Theme.primary
        : barWin.pillBorderColor(
            "media",
            activePlayShift ? Theme.alpha(Theme.primary, 0.35) : Theme.alpha(Theme.fgSurface, 0.28),
            "filled"
        )
    // Keep the text outside ClippingRect so glyphs render natively instead of through ShaderEffectSource/MultiEffect.
    scale: !shown ? 0.85 : (mediaPillM.pressed ? 0.95 : 1.0)
    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
    Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }
    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

    // Real-time audio visualizer clipped to the pill's rounded corners behind the text
    ClippingRect {
        anchors.fill: parent
        anchors.margins: mediaPill.border.width
        radius: Math.max(0, mediaPill.radius - mediaPill.border.width)
        color: "transparent"

        Canvas {
            id: mediaViz
            anchors.fill: parent
            opacity: (mediaPill.isPlaying && mediaPill.vizEnabled) ? 1.0 : 0.0
            visible: opacity > 0.01
            Behavior on opacity { NumberAnimation { duration: 240; easing.type: Easing.OutQuad } }

            property var spectrum: Core.spectrum || []
            property color barCol: mediaPill.mediaOpen
                ? Theme.alpha(Theme.fgPrimary, 0.24)
                : Theme.alpha(Theme.primary, 0.28)

            onSpectrumChanged: if (visible) requestPaint()
            onWidthChanged: if (visible) requestPaint()
            onBarColChanged: if (visible) requestPaint()

            onPaint: {
                const ctx = getContext("2d");
                ctx.clearRect(0, 0, width, height);
                if (width < 24) return;

                const padX = 6;
                const usableW = width - padX * 2;
                const step = 4.5;
                const barW = 2.2;
                const count = Math.max(4, Math.floor(usableW / step));
                const totalW = (count - 1) * step + barW;
                const startX = (width - totalW) / 2;
                const maxH = height - 6;
                const spec = spectrum || [];

                ctx.fillStyle = barCol;
                for (let i = 0; i < count; i++) {
                    let val = 0.08;
                    if (spec.length > 0) {
                        const pos = count > 1 ? (i / (count - 1)) * (spec.length - 1) : 0;
                        const lo = Math.floor(pos);
                        const hi = Math.min(spec.length - 1, lo + 1);
                        const frac = pos - lo;
                        val = Number(spec[lo] || 0) * (1 - frac) + Number(spec[hi] || 0) * frac;
                    }
                    const bh = Math.max(2.5, maxH * (0.12 + 0.88 * val));
                    const bx = startX + i * step;
                    const by = height - 3 - bh;
                    ctx.beginPath();
                    ctx.roundedRect(bx, by, barW, bh, 1.1, 1.1);
                    ctx.fill();
                }
            }
        }
    }

    MouseArea {
        id: mediaPillM
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
        onEntered: Core.playSound("hover", 0)
        onClicked: mouse => {
            if (mouse.button === Qt.MiddleButton) {
                Core.dispatch("media.togglePlay");
            } else if (mouse.button === Qt.RightButton) {
                if (mediaPill.rightClickVolume) {
                    const pt = mediaPill.mapToItem(null, mediaPill.width / 2, mediaPill.height / 2);
                    mediaPill.barWin.toggleMediaVolume(pt.x);
                } else {
                    Core.dispatch("media.togglePlay");
                }
            } else {
                mediaPill.barWin.toggleOverlay("media");
            }
        }
    }

    RowLayout {
        id: mediaPillRow
        anchors.fill: parent
        anchors.leftMargin: 4
        anchors.rightMargin: 10
        spacing: 6

        // Left icon: player icon at rest, morphs to clickable Play/Pause circle on hover
        Item {
            Layout.preferredWidth: 18
            Layout.preferredHeight: 18

            ClippingRect {
                anchors.fill: parent
                radius: 9
                color: mediaPill.showPlayBtn
                    ? (mediaPill.isBright
                        ? (mediaPill.mediaOpen ? Theme.fgPrimary : Theme.primary)
                        : Theme.fgSurface)
                    : Theme.alpha(mediaPill.isBright ? (mediaPill.mediaOpen ? Theme.fgPrimary : Theme.primary) : Theme.fgSurface, 0.0)

                scale: mediaPlayM.pressed ? 0.88 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Image {
                    id: barPlayerIcon
                    anchors.centerIn: parent
                    width: 15
                    height: 15
                    visible: !mediaPill.showPlayBtn && mediaPill.hasMedia && mediaPill.playerIconSource.length > 0 && status === Image.Ready
                    source: mediaPill.playerIconSource
                    fillMode: Image.PreserveAspectFit
                    sourceSize.width: 32
                    sourceSize.height: 32
                    smooth: true
                    mipmap: true
                }

                Text {
                    anchors.centerIn: parent
                    visible: mediaPill.showPlayBtn || !barPlayerIcon.visible
                    text: mediaPill.showPlayBtn
                        ? (mediaPill.isPlaying ? "󰏤" : "󰐊")
                        : "󰎆"
                    color: mediaPill.showPlayBtn
                        ? (mediaPill.isBright
                            ? (mediaPill.mediaOpen ? Theme.primary : Theme.fgPrimary)
                            : Theme.surfaceContainerLow)
                        : (mediaPill.mediaOpen
                            ? Theme.fgPrimary
                            : (mediaPill.isPlaying ? Theme.fgPrimaryContainer : (mediaPill.hasMedia ? Theme.fgSurface : Theme.fgSurfaceVariant)))
                    font.family: Theme.fontMono
                    font.pixelSize: mediaPill.showPlayBtn ? 11 : 12
                }
            }

            MouseArea {
                id: mediaPlayM
                anchors.fill: parent
                enabled: mediaPill.hasMedia
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onEntered: Core.playSound("hover", 0)
                onClicked: {
                    Core.playSound("tileClick", 0);
                    Core.dispatch("media.togglePlay");
                }
            }
        }

        // Scrolling marquee text with soft edge fades
        Item {
            id: marqueeClip
            Layout.fillWidth: true
            Layout.preferredHeight: 18
            Layout.alignment: Qt.AlignVCenter
            implicitWidth: mediaTitleTxt.implicitWidth
            clip: true

            readonly property real overflow: Math.max(0, mediaTitleTxt.implicitWidth - width)
            readonly property bool needsScroll: overflow > 2
            readonly property bool hovered: mediaPillM.containsMouse || mediaPlayM.containsMouse
            property real scrollX: 0

            onHoveredChanged: {
                if (hovered && needsScroll) {
                    resetAnim.stop();
                    marqueeAnim.restart();
                } else {
                    marqueeAnim.stop();
                    resetAnim.restart();
                }
            }

            Connections {
                target: mediaPill
                function onTitleTextChanged() {
                    marqueeAnim.stop();
                    resetAnim.stop();
                    marqueeClip.scrollX = 0;
                    if (marqueeClip.hovered && marqueeClip.needsScroll) {
                        marqueeAnim.restart();
                    }
                }
            }

            SequentialAnimation {
                id: marqueeAnim
                loops: Animation.Infinite
                PauseAnimation { duration: 400 }
                NumberAnimation {
                    target: marqueeClip
                    property: "scrollX"
                    to: marqueeClip.overflow
                    duration: Math.max(1200, Math.round(marqueeClip.overflow * 32))
                    easing.type: Easing.InOutSine
                }
                PauseAnimation { duration: 900 }
                NumberAnimation {
                    target: marqueeClip
                    property: "scrollX"
                    to: 0
                    duration: Math.max(900, Math.round(marqueeClip.overflow * 22))
                    easing.type: Easing.InOutSine
                }
                PauseAnimation { duration: 500 }
            }

            NumberAnimation {
                id: resetAnim
                target: marqueeClip
                property: "scrollX"
                to: 0
                duration: 320
                easing.type: Easing.OutCubic
            }

            Text {
                id: mediaTitleTxt
                anchors.verticalCenter: parent.verticalCenter
                x: -marqueeClip.scrollX
                text: mediaPill.titleText
                color: mediaPill.mediaOpen
                    ? Theme.fgPrimary
                    : (mediaPill.isPlaying ? Theme.fgPrimaryContainer : (mediaPill.hasMedia ? Theme.fgSurface : Theme.fgSurfaceVariant))
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.DemiBold
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: 16
                opacity: marqueeClip.scrollX > 1 ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: 140 } }
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: mediaPill.color }
                    GradientStop { position: 1.0; color: Theme.alpha(mediaPill.color, 0.0) }
                }
            }

            Rectangle {
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                width: 22
                opacity: (marqueeClip.needsScroll && marqueeClip.scrollX < marqueeClip.overflow - 1) ? 1.0 : 0.0
                Behavior on opacity { NumberAnimation { duration: 140 } }
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: Theme.alpha(mediaPill.color, 0.0) }
                    GradientStop { position: 1.0; color: mediaPill.color }
                }
            }
        }
    }
}
