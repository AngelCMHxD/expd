import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import QtMultimedia
import ".."
import "../../theme"

// Inline QuickLook preview & media playback pane for Launcher Search Everything mode.
Rectangle {
    id: ql

    property var preview: null
    property bool active: false
    property bool autoplay: true
    property bool muted: false
    property bool pendingAutoplay: false
    signal openFile(string path)
    signal openFolder(string path)
    signal copyPath(string path)

    readonly property string kind: (preview && preview.kind) ? String(preview.kind) : ""
    readonly property string filePath: (preview && preview.path) ? String(preview.path) : ""
    readonly property string fileUrl: (preview && preview.fileUrl) ? String(preview.fileUrl) : ""
    readonly property string fileExt: (preview && preview.ext) ? String(preview.ext).toLowerCase() : ""
    readonly property bool isAnimatedImg: kind === "image" && (fileExt === "gif" || fileExt === "webp")
    readonly property bool isMedia: kind === "video" || kind === "audio"

    radius: Theme.radiusLarge
    color: Theme.alpha(Theme.surfaceContainerHigh, 0.72)
    border.width: 1
    border.color: Theme.glassBorder
    clip: true

    function stopMedia() {
        if (mediaPlayer.playbackState !== MediaPlayer.StoppedState) {
            mediaPlayer.stop();
        }
    }

    function togglePlay() {
        if (!isMedia || fileUrl.length === 0) return;
        if (mediaPlayer.playbackState === MediaPlayer.PlayingState) {
            mediaPlayer.pause();
        } else {
            mediaPlayer.play();
        }
    }

    function fmtMs(ms) {
        const s = Math.max(0, Math.floor(ms / 1000));
        const m = Math.floor(s / 60);
        const r = s % 60;
        return m + ":" + (r < 10 ? "0" : "") + r;
    }

    onActiveChanged: {
        if (!active) {
            pendingAutoplay = false;
            stopMedia();
        } else if (autoplay && isMedia && fileUrl.length > 0) {
            mediaPlayer.source = fileUrl;
            pendingAutoplay = true;
            mediaPlayer.play();
        }
    }

    onPreviewChanged: {
        pendingAutoplay = false;
        stopMedia();
        const k = (preview && preview.kind) ? String(preview.kind) : "";
        const u = (preview && preview.fileUrl) ? String(preview.fileUrl) : "";
        if (active && (k === "video" || k === "audio") && u.length > 0) {
            mediaPlayer.source = u;
            if (autoplay) {
                pendingAutoplay = true;
                mediaPlayer.play();
            }
        } else {
            mediaPlayer.source = "";
        }
    }

    MediaPlayer {
        id: mediaPlayer
        audioOutput: AudioOutput { id: qlAudioOut; volume: 0.85; muted: ql.muted }
        videoOutput: qlVideoOut
        onMediaStatusChanged: {
            if (ql.pendingAutoplay && (mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia)) {
                ql.pendingAutoplay = false;
                if (ql.active && ql.autoplay) {
                    mediaPlayer.play();
                }
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 12
        spacing: 10

        // Header: filename + mute/autoplay toggles + kind badge
        RowLayout {
            Layout.fillWidth: true
            spacing: 6

            Text {
                Layout.fillWidth: true
                text: (ql.preview && ql.preview.name) ? String(ql.preview.name) : "QuickLook"
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 13
                font.weight: Font.DemiBold
                elide: Text.ElideMiddle
            }

            // Global mute toggle (independent of individual videos/audios)
            Rectangle {
                Layout.preferredHeight: 22
                Layout.preferredWidth: 26
                radius: 11
                color: ql.muted
                    ? Theme.alpha(Theme.error, 0.22)
                    : (muteBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer)
                Text {
                    anchors.centerIn: parent
                    text: ql.muted ? "󰖁" : "󰕾"
                    color: ql.muted ? Theme.error : Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                }
                MouseArea {
                    id: muteBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ql.muted = !ql.muted
                }
            }

            // Autoplay toggle right next to mute
            Rectangle {
                Layout.preferredHeight: 22
                Layout.preferredWidth: autoTxt.implicitWidth + 12
                radius: 11
                color: ql.autoplay
                    ? Theme.primaryContainer
                    : (autoBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer)
                Text {
                    id: autoTxt
                    anchors.centerIn: parent
                    text: ql.autoplay ? "󰐊 Auto" : "󰏤 Auto"
                    color: ql.autoplay ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 9
                    font.weight: Font.Bold
                }
                MouseArea {
                    id: autoBtnM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        ql.autoplay = !ql.autoplay;
                        if (ql.autoplay && ql.isMedia && ql.fileUrl.length > 0 && mediaPlayer.playbackState !== MediaPlayer.PlayingState) {
                            mediaPlayer.play();
                        }
                    }
                }
            }

            Rectangle {
                visible: ql.kind.length > 0
                Layout.preferredHeight: 22
                Layout.preferredWidth: qlBadge.implicitWidth + 12
                radius: 11
                color: Theme.surfaceContainerHighest
                Text {
                    id: qlBadge
                    anchors.centerIn: parent
                    text: (ql.fileExt.length > 0 ? ql.fileExt : ql.kind).toUpperCase()
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 9
                    font.weight: Font.Bold
                }
            }
        }

        // Main preview area
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: Theme.radiusMedium
            color: Theme.alpha(Theme.surfaceContainer, 0.85)
            border.width: 1
            border.color: Theme.alpha(Theme.outlineVariant, 0.4)
            clip: true

            // 1. Static image preview
            Image {
                visible: ql.kind === "image" && !ql.isAnimatedImg && ql.fileUrl.length > 0
                anchors.fill: parent
                anchors.margins: 8
                source: visible ? ql.fileUrl : ""
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                cache: false
            }

            // 2. Animated image (GIF / WebP)
            AnimatedImage {
                visible: ql.isAnimatedImg && ql.fileUrl.length > 0
                anchors.fill: parent
                anchors.margins: 8
                source: visible ? ql.fileUrl : ""
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                cache: false
                playing: visible && ql.active
            }

            // 3. Video preview + playback controls
            Item {
                visible: ql.kind === "video"
                anchors.fill: parent

                VideoOutput {
                    id: qlVideoOut
                    anchors.fill: parent
                    anchors.bottomMargin: 42
                    fillMode: VideoOutput.PreserveAspectFit
                }

                MouseArea {
                    anchors.fill: qlVideoOut
                    cursorShape: Qt.PointingHandCursor
                    onClicked: ql.togglePlay()
                }

                // Centered play overlay when not playing
                Rectangle {
                    visible: mediaPlayer.playbackState !== MediaPlayer.PlayingState
                    anchors.centerIn: qlVideoOut
                    width: 48
                    height: 48
                    radius: 24
                    color: Theme.alpha(Theme.primaryContainer, 0.92)
                    Text {
                        anchors.centerIn: parent
                        text: "󰐊"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontMono
                        font.pixelSize: 22
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ql.togglePlay()
                    }
                }
            }

            // 4. Audio preview card
            ColumnLayout {
                visible: ql.kind === "audio"
                anchors.centerIn: parent
                spacing: 12

                Rectangle {
                    Layout.alignment: Qt.AlignHCenter
                    width: 64
                    height: 64
                    radius: 32
                    color: Theme.primaryContainer
                    Text {
                        anchors.centerIn: parent
                        text: mediaPlayer.playbackState === MediaPlayer.PlayingState ? "󰏤" : "󰐊"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontMono
                        font.pixelSize: 28
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ql.togglePlay()
                    }
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: mediaPlayer.playbackState === MediaPlayer.PlayingState ? "Playing audio…" : "Click to play"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }

            // Shared media transport bar (for video & audio)
            RowLayout {
                visible: ql.isMedia
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.margins: 8
                height: 28
                spacing: 8

                Rectangle {
                    Layout.preferredWidth: 28
                    Layout.preferredHeight: 28
                    radius: 14
                    color: Theme.primaryContainer
                    Text {
                        anchors.centerIn: parent
                        text: mediaPlayer.playbackState === MediaPlayer.PlayingState ? "󰏤" : "󰐊"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontMono
                        font.pixelSize: 14
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: ql.togglePlay()
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 6
                    radius: 3
                    color: Theme.surfaceContainerHighest
                    Rectangle {
                        width: mediaPlayer.duration > 0
                            ? parent.width * Math.max(0, Math.min(1, mediaPlayer.position / mediaPlayer.duration))
                            : 0
                        height: parent.height
                        radius: 3
                        color: Theme.primary
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: mouse => {
                            if (mediaPlayer.duration > 0) {
                                mediaPlayer.position = Math.floor((mouse.x / width) * mediaPlayer.duration);
                            }
                        }
                    }
                }

                Text {
                    text: ql.fmtMs(mediaPlayer.position) + " / " + ql.fmtMs(mediaPlayer.duration)
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                }
            }

            // 5. Text / code preview
            Flickable {
                visible: ql.kind === "text"
                anchors.fill: parent
                anchors.margins: 10
                contentWidth: width
                contentHeight: txtPrev.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Text {
                    id: txtPrev
                    width: parent.width
                    text: (ql.preview && ql.preview.textPreview) ? String(ql.preview.textPreview) : ""
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                    wrapMode: Text.WrapAnywhere
                }
            }

            // 6. Folder contents preview
            ListView {
                visible: ql.kind === "dir"
                anchors.fill: parent
                anchors.margins: 8
                clip: true
                spacing: 3
                model: (ql.preview && ql.preview.children) ? ql.preview.children : []
                boundsBehavior: Flickable.StopAtBounds
                delegate: Text {
                    required property string modelData
                    width: ListView.view.width
                    text: modelData
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }
            }

            // 7. Generic / PDF / Archive fallback
            ColumnLayout {
                visible: ql.kind === "pdf" || ql.kind === "archive" || ql.kind === "file" || ql.kind === ""
                anchors.centerIn: parent
                spacing: 8

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: ql.kind === "pdf" ? "󰈦" : (ql.kind === "archive" ? "󰀼" : "󰈔")
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 42
                }
                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: ql.preview ? (ql.preview.sizeText || "") : "Select a file to preview"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                }
            }
        }

        // Metadata + quick action buttons
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    Layout.fillWidth: true
                    text: (ql.preview && ql.preview.parent) ? String(ql.preview.parent) : ""
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                    elide: Text.ElideLeft
                }
                Text {
                    text: (ql.preview && ql.preview.sizeText) ? String(ql.preview.sizeText) : ""
                    color: Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 10
                    font.weight: Font.Medium
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 28
                    radius: 14
                    color: openBtnM.containsMouse ? Theme.primary : Theme.primaryContainer
                    Text {
                        anchors.centerIn: parent
                        text: "Open (Enter)"
                        color: openBtnM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: openBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: if (ql.filePath) ql.openFile(ql.filePath)
                    }
                }

                Rectangle {
                    Layout.preferredWidth: folderTxt.implicitWidth + 18
                    Layout.preferredHeight: 28
                    radius: 14
                    color: folderBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                    Text {
                        id: folderTxt
                        anchors.centerIn: parent
                        text: "Folder"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                    MouseArea {
                        id: folderBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: if (ql.filePath) ql.openFolder(ql.filePath)
                    }
                }

                Rectangle {
                    Layout.preferredWidth: copyTxt.implicitWidth + 16
                    Layout.preferredHeight: 28
                    radius: 14
                    color: copyBtnM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                    Text {
                        id: copyTxt
                        anchors.centerIn: parent
                        text: "Copy"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                    }
                    MouseArea {
                        id: copyBtnM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: if (ql.filePath) ql.copyPath(ql.filePath)
                    }
                }
            }
        }
    }
}
