import QtQuick
import QtQuick.Layouts
import ".."
import "../settings"
import "../../theme"

// Compact volume bar shown directly below TopBarMediaPill on right-click.
// Controls the active media player's own PipeWire-Pulse app stream (with MPRIS Volume fallback).
Item {
    id: root
    signal requestClose()

    readonly property var m: Core.media || ({})
    readonly property var streams: (Core.audio && Core.audio.appStreams) ? Core.audio.appStreams : []
    readonly property real preferredWidth: 248
    readonly property real preferredHeight: col.implicitHeight + 20

    // Match the active MPRIS player to its PipeWire-Pulse sink-input stream(s).
    readonly property var matchedStream: {
        const list = streams || [];
        if (list.length === 0) return null;

        const mPid = Number(m.pid || 0);
        const de = String(m.desktopEntry || "").trim().toLowerCase();
        const pname = String(m.playerName || "").trim().toLowerCase();
        const title = String(m.title || "").trim().toLowerCase();
        const busRaw = String(m.busName || "").replace(/^org\.mpris\.MediaPlayer2\./, "");
        const busTok = busRaw.split(".")[0].toLowerCase();

        function isBrowserToken(s) {
            return s.includes("chromium") || s.includes("chrome") || s.includes("helium")
                || s.includes("firefox") || s.includes("zen") || s.includes("brave")
                || s.includes("vivaldi") || s.includes("edge") || s.includes("opera")
                || s.includes("librewolf") || s.includes("floorp");
        }

        let best = null;
        let bestScore = 0;

        for (let i = 0; i < list.length; i++) {
            const st = list[i];
            if (!st) continue;
            let score = 0;
            const sPid = Number(st.pid || 0);
            const sName = String(st.name || "").toLowerCase();
            const sBin = String(st.binary || "").toLowerCase();
            const sMedia = String(st.mediaName || "").toLowerCase();

            if (mPid > 0 && sPid > 0 && sPid === mPid) {
                score += 100;
            }
            if (title.length >= 3 && sMedia.length > 0 && (sMedia.includes(title) || title.includes(sMedia))) {
                score += 80;
            }
            if (de.length > 0 && (sBin === de || sName === de || sBin.includes(de) || sName.includes(de) || de.includes(sBin && sBin.length >= 3 ? sBin : "\u0000"))) {
                score += 50;
            }
            if (pname.length > 0 && (sName.includes(pname) || pname.includes(sName && sName.length >= 3 ? sName : "\u0000") || sBin.includes(pname))) {
                score += 40;
            }
            if (busTok.length > 0 && busTok !== "plasma-browser-integration" && (sName.includes(busTok) || sBin.includes(busTok))) {
                score += 35;
            }
            // Browser MPRIS names like "chromium.instance1234" or "Helium" vs stream "Chromium"
            if (score === 0 && (isBrowserToken(de) || isBrowserToken(pname) || isBrowserToken(busTok))
                && (isBrowserToken(sName) || isBrowserToken(sBin))) {
                score += 20;
            }

            if (score > bestScore) {
                bestScore = score;
                best = st;
            }
        }
        return best;
    }

    readonly property bool hasStream: matchedStream !== null
    readonly property bool hasMprisVol: !hasStream && m.volume !== undefined && m.volume !== null && !isNaN(Number(m.volume))
    readonly property bool canControl: hasStream || hasMprisVol
    readonly property real currentVolume: hasStream
        ? Number(matchedStream.volume || 0)
        : (hasMprisVol ? Number(m.volume || 0) : 0)
    readonly property bool isMuted: hasStream ? Boolean(matchedStream.muted) : (hasMprisVol && currentVolume <= 0.001)
    readonly property string appLabel: {
        if (matchedStream && matchedStream.name) return String(matchedStream.name);
        if (m.playerName) return String(m.playerName);
        if (m.desktopEntry) return String(m.desktopEntry);
        return "Media";
    }
    readonly property string playerIconSource: {
        const de = String(m.desktopEntry || m.playerName || "");
        return de.length > 0 ? ("image://expressive/app/" + encodeURIComponent(de)) : "";
    }

    property real _savedMprisVol: 1.0
    property real _pendingEmitVol: -1.0

    Timer {
        id: volEmitTimer
        interval: 28
        repeat: false
        onTriggered: {
            if (root._pendingEmitVol >= 0) {
                const v = root._pendingEmitVol;
                root._pendingEmitVol = -1.0;
                root.setAppVolume(v);
            }
        }
    }

    Timer {
        id: volSettleTimer
        interval: 220
        repeat: false
    }

    function scheduleAppVolume(v) {
        _pendingEmitVol = v;
        if (!volEmitTimer.running) {
            volEmitTimer.start();
        }
    }

    function flushAppVolume() {
        volEmitTimer.stop();
        if (_pendingEmitVol >= 0) {
            const v = _pendingEmitVol;
            _pendingEmitVol = -1.0;
            setAppVolume(v);
        }
        volSettleTimer.restart();
    }

    function setAppVolume(v) {
        const clamped = Math.max(0.0, Math.min(1.0, v));
        if (hasStream) {
            Core.dispatch("audio.setAppVolume", { index: matchedStream.index, value: clamped });
            if (clamped > 0.01 && isMuted) {
                Core.dispatch("audio.toggleAppMute", { index: matchedStream.index });
            }
        } else if (hasMprisVol) {
            if (clamped > 0.01) _savedMprisVol = clamped;
            Core.dispatch("media.setVolume", { value: clamped });
        }
    }

    function toggleAppMute() {
        if (hasStream) {
            Core.dispatch("audio.toggleAppMute", { index: matchedStream.index });
        } else if (hasMprisVol) {
            if (isMuted) {
                Core.dispatch("media.setVolume", { value: Math.max(0.1, _savedMprisVol) });
            } else {
                _savedMprisVol = Math.max(0.1, currentVolume);
                Core.dispatch("media.setVolume", { value: 0.0 });
            }
        }
    }

    WheelHandler {
        enabled: root.canControl
        acceptedDevices: PointerDevice.AllDevices
        onWheel: event => {
            const dy = Number(event.angleDelta.y || 0);
            if (dy === 0) return;
            event.accepted = true;
            const step = dy > 0 ? 0.05 : -0.05;
            root.setAppVolume(root.currentVolume + step);
        }
    }

    ColumnLayout {
        id: col
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        anchors.topMargin: 10
        spacing: 5

        RowLayout {
            Layout.fillWidth: true
            spacing: 7

            Item {
                Layout.preferredWidth: 14
                Layout.preferredHeight: 14

                Image {
                    id: appIcon
                    anchors.fill: parent
                    visible: root.playerIconSource.length > 0 && status === Image.Ready
                    source: root.playerIconSource
                    sourceSize.width: 28
                    sourceSize.height: 28
                    fillMode: Image.PreserveAspectFit
                    smooth: true
                    mipmap: true
                }

                Text {
                    anchors.centerIn: parent
                    visible: !appIcon.visible
                    text: "󰎆"
                    color: Theme.primary
                    font.family: Theme.fontMono
                    font.pixelSize: 12
                }
            }

            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: root.appLabel
                color: Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }

            Text {
                visible: root.canControl
                text: volSlider.pressed
                    ? (Math.round(volSlider.value * 100) + "%")
                    : (root.isMuted ? "Muted" : (Math.round(root.currentVolume * 100) + "%"))
                color: (!volSlider.pressed && root.isMuted) ? Theme.error : Theme.primary
                font.family: Theme.fontMono
                font.pixelSize: 11
                font.weight: Font.DemiBold
            }
        }

        RowLayout {
            visible: root.canControl
            Layout.fillWidth: true
            spacing: 8

            M3ESlider {
                id: volSlider
                Layout.fillWidth: true
                Layout.preferredHeight: 26
                Layout.alignment: Qt.AlignVCenter
                from: 0.0
                to: 1.0
                value: Math.max(0.0, Math.min(1.0, root.currentVolume))
                accentColor: (!pressed && root.isMuted) ? Theme.outlineVariant : Theme.primary
                onMoved: {
                    volSettleTimer.stop();
                    root.scheduleAppVolume(value);
                }
                onDragFinished: root.flushAppVolume()

                Binding {
                    target: volSlider
                    property: "value"
                    value: Math.max(0.0, Math.min(1.0, root.currentVolume))
                    when: !volSlider.pressed && !volSettleTimer.running
                }
            }

            Rectangle {
                Layout.preferredWidth: 28
                Layout.preferredHeight: 28
                Layout.alignment: Qt.AlignVCenter
                radius: 14
                color: root.isMuted
                    ? Theme.error
                    : (muteM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                scale: muteM.pressed ? 0.90 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "volume"
                    iconSize: 14
                    color: root.isMuted ? Theme.fgError : Theme.fgSurface
                    errorColor: color
                    stateVolume: root.currentVolume
                    stateMuted: root.isMuted
                }

                MouseArea {
                    id: muteM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        root.toggleAppMute();
                    }
                }
            }
        }

        Text {
            visible: !root.canControl
            Layout.fillWidth: true
            text: "No active audio stream for this player"
            color: Theme.fgSurfaceVariant
            font.family: Theme.fontSans
            font.pixelSize: 11
        }
    }
}
