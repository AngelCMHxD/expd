import QtQuick
import QtQuick.Layouts
import Quickshell.Widgets
import "../../theme"
import "../../services"

ClippingRectangle {
    id: mediaPill
    required property var barWin
    readonly property bool mediaOpen: ShellState.activeOverlay === "media" && Umbriel.isOverlayOutput(mediaPill.barWin.modelData)
    readonly property bool isBright: mediaOpen || Media.isPlaying
    readonly property bool showPlayBtn: mediaPillM.containsMouse || mediaPlayM.containsMouse

    readonly property bool shown: ShellState.isTopBarItemEnabled("media") && Media.hasPlayer && Media.title.length > 0
    visible: opacity > 0.01 || Layout.preferredWidth > 1
    opacity: shown ? 1.0 : 0.0
    Layout.preferredHeight: 24
    Layout.preferredWidth: shown ? Math.min(184, mediaPillRow.implicitWidth + 14) : 0
    radius: 12
    color: mediaOpen
        ? Theme.primary
        : (Media.isPlaying ? Theme.primaryContainer : Theme.surfaceContainerLow)
    border.width: 1
    border.color: mediaOpen
        ? Theme.primary
        : (Media.isPlaying ? Theme.alpha(Theme.primary, 0.35) : Theme.alpha(Theme.fgSurface, 0.28))
    contentUnderBorder: true

    scale: !shown ? 0.85 : (mediaPillM.pressed ? 0.95 : 1.0)
    Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
    Behavior on Layout.preferredWidth { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.5 } }
    Behavior on color { ColorAnimation { duration: Motion.fast } }
    Behavior on border.color { ColorAnimation { duration: Motion.fast } }

    // Real-time audio visualizer behind the pill content (adapts bar count to any pill width)
    Canvas {
        id: mediaViz
        anchors.fill: parent
        opacity: (Media.isPlaying && ShellState.mediaVisualizer) ? 1.0 : 0.0
        visible: opacity > 0.01
        Behavior on opacity { NumberAnimation { duration: 240; easing.type: Easing.OutQuad } }

        property var spectrum: Media.spectrum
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

    // Pill body click opens MediaShade (placed BELOW mediaPillRow so left play/pause button wins clicks)
    MouseArea {
        id: mediaPillM
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: mouse => {
            if (mouse.button === Qt.RightButton) Media.togglePlay();
            else ShellState.toggleOverlay("media", mediaPill.barWin.outputName);
        }
    }

    RowLayout {
        id: mediaPillRow
        anchors.fill: parent
        anchors.leftMargin: 4
        anchors.rightMargin: 10
        spacing: 6

        // Left icon: shows player app icon at rest, morphs to clickable Play/Pause circle on hover/open
        Item {
            Layout.preferredWidth: 18
            Layout.preferredHeight: 18

            ClippingRectangle {
                anchors.fill: parent
                radius: 9
                color: mediaPill.showPlayBtn
                    ? (mediaPill.isBright
                        ? (mediaPill.mediaOpen ? Theme.fgPrimary : Theme.primary)
                        : Theme.fgSurface)
                    : "transparent"

                scale: mediaPlayM.pressed ? 0.88 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Image {
                    id: barPlayerIcon
                    anchors.centerIn: parent
                    width: 15
                    height: 15
                    visible: !mediaPill.showPlayBtn && (Media.playerIconSource.length > 0 || Media.artUrl.length > 0) && status === Image.Ready
                    source: Media.playerIconSource.length > 0 ? Media.playerIconSource : Media.artUrl
                    fillMode: Media.playerIconSource.length > 0 ? Image.PreserveAspectFit : Image.PreserveAspectCrop
                    sourceSize.width: 32
                    sourceSize.height: 32
                    smooth: true
                    mipmap: true
                }

                Text {
                    anchors.centerIn: parent
                    visible: mediaPill.showPlayBtn || !barPlayerIcon.visible
                    text: mediaPill.showPlayBtn
                        ? (Media.isPlaying ? "󰏤" : "󰐊")
                        : "󰎆"
                    color: mediaPill.showPlayBtn
                        ? (mediaPill.isBright
                            ? (mediaPill.mediaOpen ? Theme.primary : Theme.fgPrimary)
                            : Theme.surfaceContainerLow)
                        : (mediaPill.mediaOpen
                            ? Theme.fgPrimary
                            : (Media.isPlaying ? Theme.fgPrimaryContainer : Theme.fgSurface))
                    font.family: Theme.fontMono
                    font.pixelSize: mediaPill.showPlayBtn ? 11 : 12
                }
            }

            MouseArea {
                id: mediaPlayM
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: Media.togglePlay()
            }
        }

        // Scrolling marquee text with soft edge fade-out (no ellipsis)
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
                target: Media
                function onTitleChanged() {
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
                text: Media.title
                color: mediaPill.mediaOpen
                    ? Theme.fgPrimary
                    : (Media.isPlaying ? Theme.fgPrimaryContainer : Theme.fgSurface)
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.DemiBold
                Behavior on color { ColorAnimation { duration: Motion.fast } }
            }

            // Soft left-edge fade when scrolled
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

            // Soft right-edge fade when overflowing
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
