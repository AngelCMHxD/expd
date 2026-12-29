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
    readonly property var savedApps: (Core.audio && Core.audio.savedAppVolumes) ? Core.audio.savedAppVolumes : []
    readonly property bool hasPlayer: Boolean(m.hasPlayer)
    readonly property string playerDesktopEntry: String(m.desktopEntry || "").trim()
    readonly property string playerNameStr: String(m.playerName || "").trim()
    readonly property string playerBusTok: String(m.busName || "").replace(/^org\.mpris\.MediaPlayer2\./, "").split(".")[0].trim()
    readonly property string playerAppKey: {
        const de = playerDesktopEntry.toLowerCase();
        if (de.length > 0) return de;
        const pn = playerNameStr.toLowerCase();
        if (pn.length > 0) return pn;
        const bt = playerBusTok.toLowerCase();
        if (bt.length > 0 && bt !== "plasma-browser-integration") return bt;
        return "";
    }
    readonly property real preferredWidth: 248
    readonly property real preferredHeight: col.implicitHeight + 20

    // Match the active MPRIS player to its PipeWire-Pulse sink-input stream(s).
    readonly property var streamMatch: {
        const list = streams || [];
        if (list.length === 0) return { primary: null, targets: [] };

        const mPid = Number(m.pid || 0);
        const de = playerDesktopEntry.toLowerCase();
        const pname = playerNameStr.toLowerCase();
        const title = String(m.title || "").trim().toLowerCase();
        const busTok = playerBusTok.toLowerCase();

        function isBrowserToken(s) {
            return s.includes("chromium") || s.includes("chrome") || s.includes("helium")
                || s.includes("firefox") || s.includes("zen") || s.includes("brave")
                || s.includes("vivaldi") || s.includes("edge") || s.includes("opera")
                || s.includes("librewolf") || s.includes("floorp");
        }

        let best = null;
        let bestScore = 0;
        let bestSpecific = false;
        const scored = [];

        for (let i = 0; i < list.length; i++) {
            const st = list[i];
            if (!st) continue;
            let score = 0;
            let specific = false;
            const sPid = Number(st.pid || 0);
            const sName = String(st.name || "").toLowerCase();
            const sBin = String(st.binary || "").toLowerCase();
            const sAppId = String(st.appId || "").toLowerCase();
            const sMedia = String(st.mediaName || "").toLowerCase();

            if (mPid > 0 && sPid > 0 && sPid === mPid) {
                score += 120;
                specific = true;
            }
            if (de.length > 0 && (sBin === de || sAppId === de || sName === de)) {
                score += 90;
            } else if (de.length >= 3 && (sBin.includes(de) || sAppId.includes(de) || sName.includes(de) || de.includes(sBin && sBin.length >= 3 ? sBin : "\u0000"))) {
                score += 65;
            }
            if (pname.length > 0 && (sBin === pname || sAppId === pname || sName === pname)) {
                score += 70;
            } else if (pname.length >= 3 && (sBin.includes(pname) || sAppId.includes(pname) || sName.includes(pname) || pname.includes(sName && sName.length >= 3 ? sName : "\u0000"))) {
                score += 45;
            }
            if (busTok.length > 0 && busTok !== "plasma-browser-integration" && (sBin === busTok || sAppId === busTok || sName === busTok)) {
                score += 55;
            } else if (busTok.length >= 3 && busTok !== "plasma-browser-integration" && (sBin.includes(busTok) || sAppId.includes(busTok) || sName.includes(busTok))) {
                score += 35;
            }
            // Only score media.name title matches when both strings are specific enough to avoid false positives.
            if (title.length >= 4 && sMedia.length >= 4 && (sMedia === title || sMedia.includes(title) || title.includes(sMedia))) {
                score += 40;
                specific = true;
            }
            // Browser MPRIS names like "chromium.instance1234" or "Helium" vs stream "Chromium"
            if (score === 0 && (isBrowserToken(de) || isBrowserToken(pname) || isBrowserToken(busTok))
                && (isBrowserToken(sName) || isBrowserToken(sBin))) {
                score += 20;
            }

            if (score > 0) {
                const appScore = score;
                if (!Boolean(st.corked)) {
                    score += 25;
                }
                scored.push({ stream: st, score: score, appScore: appScore, specific: specific });
                if (score > bestScore) {
                    bestScore = score;
                    best = st;
                    bestSpecific = specific;
                }
            }
        }

        if (!best) return { primary: null, targets: [] };

        let targets = [best];
        if (!bestSpecific) {
            const bestName = String(best.name || "").toLowerCase();
            const bestBin = String(best.binary || "").toLowerCase();
            targets = scored
                .filter(item => {
                    const st = item.stream;
                    const sn = String(st.name || "").toLowerCase();
                    const sb = String(st.binary || "").toLowerCase();
                    return (bestName.length > 0 && sn === bestName)
                        || (bestBin.length > 0 && sb === bestBin);
                })
                .map(item => item.stream);
            if (targets.length === 0) targets = [best];
        }

        return { primary: best, targets: targets };
    }

    readonly property var matchedStream: streamMatch.primary
    readonly property var matchedSavedApp: {
        if (matchedStream !== null) return null;
        const list = savedApps || [];
        if (list.length === 0) return null;

        const de = playerDesktopEntry.toLowerCase();
        const pname = playerNameStr.toLowerCase();
        const busTok = playerBusTok.toLowerCase();

        let best = null;
        let bestScore = 0;

        for (let i = 0; i < list.length; i++) {
            const entry = list[i];
            if (!entry) continue;
            let score = 0;
            const eKey = String(entry.key || "").toLowerCase();
            const eName = String(entry.name || "").toLowerCase();
            const eBin = String(entry.binary || "").toLowerCase();

            if (de.length > 0) {
                if (eKey === de || eBin === de || eName === de) score += 70;
                else if (eBin.includes(de) || eName.includes(de) || (eBin.length >= 3 && de.includes(eBin))) score += 50;
            }
            if (pname.length > 0) {
                if (eName === pname || eKey === pname) score += 60;
                else if (eName.includes(pname) || (eName.length >= 3 && pname.includes(eName)) || eBin.includes(pname)) score += 40;
            }
            if (busTok.length > 0 && busTok !== "plasma-browser-integration") {
                if (eKey === busTok || eName === busTok || eBin === busTok) score += 45;
                else if (eName.includes(busTok) || eBin.includes(busTok)) score += 30;
            }

            if (score > bestScore) {
                bestScore = score;
                best = entry;
            }
        }
        return best;
    }

    readonly property bool hasStream: matchedStream !== null
    readonly property bool hasMprisVol: !hasStream
        && matchedSavedApp === null
        && Boolean(m.volumeWritable)
        && m.volume !== undefined
        && m.volume !== null
        && !isNaN(Number(m.volume))
    readonly property bool hasPendingApp: !hasStream
        && !hasMprisVol
        && hasPlayer
        && (matchedSavedApp !== null || playerAppKey.length > 0)
    readonly property bool canControl: hasStream || hasMprisVol || hasPendingApp
    readonly property real currentVolume: hasStream
        ? Number(matchedStream.volume || 0)
        : (hasMprisVol
            ? Number(m.volume || 0)
            : (hasPendingApp ? (matchedSavedApp ? Number(matchedSavedApp.volume || 0) : 1.0) : 0))
    readonly property bool isMuted: hasStream
        ? Boolean(matchedStream.muted)
        : (hasMprisVol
            ? (currentVolume <= 0.001)
            : (hasPendingApp && matchedSavedApp ? Boolean(matchedSavedApp.muted) : false))
    readonly property string appLabel: {
        if (matchedStream && matchedStream.name) return String(matchedStream.name);
        if (m.playerName) return String(m.playerName);
        if (matchedSavedApp && matchedSavedApp.name) return String(matchedSavedApp.name);
        if (m.desktopEntry) return String(m.desktopEntry);
        return "Media";
    }
    readonly property string playerIconSource: {
        const de = String(m.desktopEntry || m.playerName || "");
        return de.length > 0 ? ("image://expressive/app/" + encodeURIComponent(de)) : "";
    }

    property real _savedMprisVol: 1.0
    property real _pendingEmitVol: -1.0
    readonly property real volumeMax: Math.max(1.0, Math.min(1.5, currentVolume > 1.0 ? 1.5 : 1.0))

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
        const clamped = Math.max(0.0, Math.min(root.volumeMax, v));
        if (hasStream) {
            const targets = streamMatch.targets || [matchedStream];
            for (let i = 0; i < targets.length; i++) {
                const st = targets[i];
                if (!st) continue;
                Core.dispatch("audio.setAppVolume", { index: st.index, value: clamped });
                if (clamped > 0.01 && Boolean(st.muted)) {
                    Core.dispatch("audio.setAppMute", { index: st.index, muted: false });
                }
            }
        } else if (hasMprisVol) {
            if (clamped > 0.01) _savedMprisVol = clamped;
            Core.dispatch("media.setVolume", { value: clamped });
        } else if (hasPendingApp) {
            Core.dispatch("audio.setPendingAppVolume", {
                key: matchedSavedApp ? String(matchedSavedApp.key || playerAppKey) : playerAppKey,
                name: playerNameStr || (matchedSavedApp ? String(matchedSavedApp.name || "") : ""),
                binary: playerDesktopEntry || (matchedSavedApp ? String(matchedSavedApp.binary || "") : ""),
                value: clamped
            });
        }
    }

    function toggleAppMute() {
        if (hasStream) {
            const targetMute = !Boolean(matchedStream.muted);
            const targets = streamMatch.targets || [matchedStream];
            for (let i = 0; i < targets.length; i++) {
                const st = targets[i];
                if (!st) continue;
                if (Boolean(st.muted) !== targetMute) {
                    Core.dispatch("audio.setAppMute", { index: st.index, muted: targetMute });
                }
            }
        } else if (hasMprisVol) {
            if (isMuted) {
                Core.dispatch("media.setVolume", { value: Math.max(0.1, _savedMprisVol) });
            } else {
                _savedMprisVol = Math.max(0.1, currentVolume);
                Core.dispatch("media.setVolume", { value: 0.0 });
            }
        } else if (hasPendingApp) {
            Core.dispatch("audio.togglePendingAppMute", {
                key: matchedSavedApp ? String(matchedSavedApp.key || playerAppKey) : playerAppKey,
                name: playerNameStr || (matchedSavedApp ? String(matchedSavedApp.name || "") : ""),
                binary: playerDesktopEntry || (matchedSavedApp ? String(matchedSavedApp.binary || "") : "")
            });
        }
    }

    readonly property bool sliderActive: volSlider.pressed || volSettleTimer.running

    WheelHandler {
        enabled: root.canControl
        acceptedDevices: PointerDevice.AllDevices
        onWheel: event => {
            const dy = Number(event.angleDelta.y || 0);
            if (dy === 0) return;
            event.accepted = true;
            const step = dy > 0 ? 0.05 : -0.05;
            const base = root.sliderActive ? volSlider.value : root.currentVolume;
            const next = Math.max(0.0, Math.min(root.volumeMax, base + step));
            volSettleTimer.restart();
            volSlider.value = next;
            root.setAppVolume(next);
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
                text: root.sliderActive
                    ? (Math.round(volSlider.value * 100) + "%")
                    : (root.isMuted ? "Muted" : (Math.round(root.currentVolume * 100) + "%"))
                color: (!root.sliderActive && root.isMuted) ? Theme.error : Theme.primary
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
                to: root.volumeMax
                value: Math.max(0.0, Math.min(root.volumeMax, root.currentVolume))
                accentColor: (!root.sliderActive && root.isMuted) ? Theme.outlineVariant : Theme.primary
                onMoved: {
                    volSettleTimer.stop();
                    root.scheduleAppVolume(value);
                }
                onDragFinished: root.flushAppVolume()

                Binding {
                    target: volSlider
                    property: "value"
                    value: Math.max(0.0, Math.min(root.volumeMax, root.currentVolume))
                    when: !volSlider.pressed && !volSettleTimer.running
                    restoreMode: Binding.RestoreNone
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
