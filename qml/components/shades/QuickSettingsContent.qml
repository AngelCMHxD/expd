import QtQuick
import QtQuick.Layouts
import ".."
import "../plugins"
import "../../theme"

// Android 17 / M3E Quick Settings Control Center + Inline Subpages (Wi-Fi, Bluetooth, Audio)
// using the unified GTK4 rounded-stroke + soft-inner-fill VectorIcon language.
Item {
    id: qsRoot

    property string initialPage: ""
    property string activePage: ""
    property int pageSlideDir: 1

    signal requestClose()
    signal openOverlay(string name)
    signal openSettings(string tab)
    signal requestCapture(string mode)
    signal tooltipRequested(var target, string text)
    signal tooltipDismissed(var target, bool immediate)

    readonly property real preferredWidth: activePage === "sysmon" ? 500 : 372
    readonly property real preferredHeight: (activePage === "" ? mainCol.implicitHeight : (activePage === "edit" ? editTilesPage.implicitHeight : subPageCol.implicitHeight)) + 32

    // Live QS tile order & 1x1 / 2x1 spans persisted in Rust config.toml
    readonly property var qsTileOrder: {
        const raw = (Core.config && Core.config.qsTiles && Core.config.qsTiles.length !== undefined)
            ? Core.config.qsTiles
            : ["wifi", "bluetooth", "mic", "theme", "dnd", "ppd", "screenshot", "audio", "visualizer"];
        const out = [];
        for (let i = 0; i < raw.length; i++) out.push(String(raw[i]));
        return out;
    }
    readonly property var qsTileSpans: (Core.config && Core.config.qsTileSpans) ? Core.config.qsTileSpans : ({})
    function qsTileSpan(id) {
        return Number(qsTileSpans[id] || 2) <= 1 ? 1 : 2;
    }
    function pluginQsTileSpec(slotRef) {
        const s = String(slotRef || "");
        if (!s.startsWith("plugin:")) return null;
        const parts = s.slice(7).split(":");
        if (parts.length !== 2) return null;
        const items = (Core.plugins && Core.plugins.items) ? Core.plugins.items : null;
        if (!items) return null;
        const rec = items[parts[0]];
        if (!rec || rec.status !== "ok" || !rec.qsTiles) return null;
        for (let i = 0; i < rec.qsTiles.length; i++) {
            const t = rec.qsTiles[i];
            if (t && String(t.id || "") === parts[1]) {
                return {
                    pluginId: parts[0],
                    tileId: parts[1],
                    name: String(t.name || rec.name || parts[1]),
                    style: String(t.style || "toggle"),
                    icon: String(t.icon || rec.icon || ""),
                    menuEntryUrl: String(t.menuEntryUrl || ""),
                    entryUrl: String(t.entryUrl || ""),
                    onToggle: t.onToggle || [],
                    data: t.data || ({})
                };
            }
        }
        return null;
    }

    readonly property var packedQsTiles: {
        const cols = 4;
        let col = 0;
        let row = 0;
        const map = {};
        for (let i = 0; i < qsTileOrder.length; i++) {
            const id = qsTileOrder[i];
            if (id === "ppd" && !hasPowerProfiles) continue;
            if (id === "screenshot" && !featureScreenshots) continue;
            if (id.startsWith("plugin:") && !pluginQsTileSpec(id)) continue;
            const sp = qsTileSpan(id);
            if (col + sp > cols) {
                row += 1;
                col = 0;
            }
            map[id] = { col: col, row: row, span: sp };
            col += sp;
        }
        return { map: map, rows: row + 1 };
    }

    readonly property bool isDark: Boolean(Core.config && Core.config.darkMode)
    readonly property bool featureScreenshots: !Core.config || Core.config.featureScreenshots !== false
    readonly property bool screenshotInstant: Boolean(Core.config && Core.config.screenshotInstant)
    readonly property bool screenshotCopyClip: (Core.config && Core.config.screenshotCopyClipboard !== undefined) ? Boolean(Core.config.screenshotCopyClipboard) : true
    readonly property bool screenshotWindowSnap: (Core.config && Core.config.screenshotWindowSnap !== undefined) ? Boolean(Core.config.screenshotWindowSnap) : true
    readonly property int screenshotDelaySec: Number((Core.config && Core.config.screenshotDelaySec) || 0)
    readonly property string screenshotFormat: String((Core.config && Core.config.screenshotFormat) || "png")
    readonly property string screenshotMoveKey: String((Core.config && Core.config.screenshotMoveKey) || "shift")
    readonly property bool screenshotShowCrosshair: (Core.config && Core.config.screenshotShowCrosshair !== undefined) ? Boolean(Core.config.screenshotShowCrosshair) : true
    readonly property bool screenshotShowLoupe: (Core.config && Core.config.screenshotShowLoupe !== undefined) ? Boolean(Core.config.screenshotShowLoupe) : true
    readonly property string screenshotDir: String((Core.config && Core.config.screenshotDir) || "~/Pictures/Screenshots")
    readonly property var nlState: Core.nightLight || ({})
    readonly property bool nightLightOn: nlState.enabled !== undefined ? Boolean(nlState.enabled) : Boolean(Core.config && Core.config.nightLightEnabled)
    readonly property int nightLightTemp: Number(nlState.currentKelvin || (nightLightOn ? ((Core.config && Core.config.nightLightTemp) || 4000) : 6500))
    readonly property real nightLightIntensity: Number(nlState.currentIntensity || 0)
    readonly property int nightLightDirection: Number(nlState.direction || 0)
    readonly property var nightLightSchedule: (nlState.schedule && nlState.schedule.length > 0)
        ? nlState.schedule
        : ((Core.config && Core.config.nightLightSchedule && Core.config.nightLightSchedule.length > 0)
            ? Core.config.nightLightSchedule
            : [{ time: "07:00", intensity: 0 }, { time: "20:00", intensity: 40 }, { time: "23:00", intensity: 80 }])
    readonly property bool soundsOn: Boolean(Core.config && Core.config.soundsEnabled)
    readonly property real soundsVolume: (Core.config && Core.config.soundsVolume !== undefined) ? Number(Core.config.soundsVolume) : 0.45
    readonly property string soundsProfile: (Core.config && Core.config.soundsProfile) ? String(Core.config.soundsProfile) : "tactile"
    readonly property bool soundsMuteFullscreen: (Core.config && Core.config.soundsMuteFullscreen !== undefined) ? Boolean(Core.config.soundsMuteFullscreen) : true
    readonly property bool soundsMuteDnd: (Core.config && Core.config.soundsMuteDnd !== undefined) ? Boolean(Core.config.soundsMuteDnd) : true
    readonly property var soundsEvents: (Core.config && Core.config.soundsEvents) ? Core.config.soundsEvents : ({})
    readonly property var soundsTuning: (Core.config && Core.config.soundsTuning) ? Core.config.soundsTuning : ({})
    readonly property real soundsGlideRoughness: (Core.config && Core.config.soundsGlideRoughness !== undefined) ? Number(Core.config.soundsGlideRoughness) : 1.0
    readonly property bool isGlideCustom: Math.abs(soundsGlideRoughness - 1.0) > 0.015
    readonly property var soundsScroll: (Core.config && Core.config.soundsScroll) ? Core.config.soundsScroll : ({})
    readonly property string soundsScrollStyle: (soundsScroll.style !== undefined && String(soundsScroll.style).length > 0) ? String(soundsScroll.style) : "ratchet"
    readonly property real soundsScrollClickiness: soundsScroll.clickiness !== undefined ? Number(soundsScroll.clickiness) : 0.78
    readonly property real soundsScrollDecay: soundsScroll.decay !== undefined ? Number(soundsScroll.decay) : 0.22
    readonly property real soundsScrollDirPitch: soundsScroll.directionPitch !== undefined ? Number(soundsScroll.directionPitch) : 0.35
    readonly property real soundsScrollSpeedAccent: soundsScroll.speedAccent !== undefined ? Number(soundsScroll.speedAccent) : 0.45
    readonly property bool soundsScrollHorizontal: soundsScroll.horizontal !== undefined ? Boolean(soundsScroll.horizontal) : true
    readonly property bool isScrollCustom: soundsScrollStyle !== "ratchet"
        || Math.abs(soundsScrollClickiness - 0.78) > 0.015
        || Math.abs(soundsScrollDecay - 0.22) > 0.015
        || Math.abs(soundsScrollDirPitch - 0.35) > 0.015
        || Math.abs(soundsScrollSpeedAccent - 0.45) > 0.015
        || !soundsScrollHorizontal
    property string expandedSoundKey: ""
    property bool _soundSliderDragging: false
    property double _lastSoundPreviewMs: 0
    property bool _scrollDirPreviewUp: true
    property int _scrollSpinStep: 0
    readonly property bool soundsEvdevDenied: Boolean(Core.sounds && Core.sounds.evdevPermissionDenied)
    readonly property int soundsEvdevCount: Number((Core.sounds && Core.sounds.evdevDeviceCount) || 0)
    readonly property bool soundsMutedByFs: Boolean(Core.sounds && Core.sounds.mutedByFullscreen)
    readonly property bool soundsMutedByDnd: Boolean(Core.sounds && Core.sounds.mutedByDnd)
    readonly property var soundsCustomPacks: (Core.sounds && Core.sounds.customPacks) ? Core.sounds.customPacks : []
    readonly property var soundsAllProfiles: {
        const list = [
            { id: "tactile", label: "Tactile" },
            { id: "expressive", label: "Expressive" },
            { id: "minimal", label: "Minimal" },
            { id: "mechanical", label: "Mechanical" }
        ];
        const packs = soundsCustomPacks || [];
        for (let i = 0; i < packs.length; i++) {
            list.push({ id: String(packs[i]), label: String(packs[i]), custom: true });
        }
        return list;
    }
    readonly property string soundsProfileLabel: {
        const p = soundsProfile;
        if (p === "tactile") return "Tactile";
        if (p === "expressive") return "Expressive";
        if (p === "minimal") return "Minimal";
        if (p === "mechanical") return "Mechanical";
        return p;
    }
    property bool soundsCmdCopied: false

    Timer {
        id: soundsCmdCopiedTimer
        interval: 1600
        onTriggered: qsRoot.soundsCmdCopied = false
    }

    Timer {
        id: qsScrollSpinTimer
        interval: 34
        repeat: true
        onTriggered: {
            const s = qsRoot._scrollSpinStep;
            if (s >= 6) {
                stop();
                return;
            }
            const spd = Math.min(1.0, 0.2 + s * 0.16);
            Core.playSound("scrollWheel", 1.0 + spd);
            qsRoot._scrollSpinStep = s + 1;
        }
    }

    function previewScrollSpin() {
        if (!soundsOn) return;
        _scrollSpinStep = 1;
        Core.playSound("scrollWheel", 1.15);
        qsScrollSpinTimer.restart();
    }

    function soundEventOn(key) {
        return soundsEvents[key] !== undefined ? Boolean(soundsEvents[key]) : true;
    }

    function soundEventVol(key) {
        const entry = soundsTuning[key];
        return (entry && entry.volume !== undefined) ? Number(entry.volume) : 1.0;
    }

    function soundEventPitch(key) {
        const entry = soundsTuning[key];
        return (entry && entry.pitch !== undefined) ? Number(entry.pitch) : 1.0;
    }

    function pitchToSemitones(pitch) {
        const p = Math.max(0.5, Math.min(2.0, Number(pitch || 1.0)));
        return Math.round((12.0 * Math.log(p) / Math.LN2) * 2.0) / 2.0;
    }

    function semitonesToPitch(st) {
        return Math.pow(2.0, Number(st) / 12.0);
    }

    function formatSemitones(st) {
        const r = Math.round(st * 10) / 10;
        if (Math.abs(r) < 0.05) return "0 st";
        return (r > 0 ? "+" : "") + r + " st";
    }

    function isSoundTuned(key) {
        if (key === "scrollWheel" && isScrollCustom) return true;
        if (key === "mouseMove" && isGlideCustom) return true;
        return Math.abs(soundEventVol(key) - 1.0) > 0.015 || Math.abs(soundEventPitch(key) - 1.0) > 0.015;
    }

    readonly property bool anySoundTuned: {
        const keys = ["mouseClick", "keyPress", "mouseMove", "scrollWheel", "panels", "tiles", "sliders", "toggles", "settingsButtons", "hover"];
        for (let i = 0; i < keys.length; i++) {
            if (isSoundTuned(keys[i])) return true;
        }
        return false;
    }

    function previewTunedSound(previewEv, pval) {
        if (!previewEv || !soundsOn) return;
        const now = Date.now();
        if (now - _lastSoundPreviewMs < 110) return;
        _lastSoundPreviewMs = now;
        Core.playSound(previewEv, pval);
    }

    component MiniTuneSlider: Item {
        id: mts
        property real from: 0.0
        property real to: 1.0
        property real stepSize: 0.05
        property real value: 0.5
        property bool showCenterMark: false
        signal valueEdited(real v)
        signal draggingChanged(bool active)

        Layout.fillWidth: true
        Layout.preferredHeight: 22
        implicitHeight: 22

        readonly property real span: Math.max(0.0001, to - from)
        property real _dragVal: value
        readonly property real effVal: mtsM.dragging ? _dragVal : value
        readonly property real frac: Math.max(0.0, Math.min(1.0, (effVal - from) / span))
        readonly property real handleW: mtsM.pressed ? 3 : 4
        readonly property real handleH: mtsM.pressed ? 18 : 15
        readonly property real gap: 4
        readonly property real handleX: 2 + Math.max(1, width - 4) * frac

        function snapVal(raw) {
            const c = Math.max(from, Math.min(to, raw));
            if (stepSize > 0) {
                const steps = Math.round((c - from) / stepSize);
                return Math.max(from, Math.min(to, from + steps * stepSize));
            }
            return c;
        }

        function applyX(mx) {
            const f = Math.max(0.0, Math.min(1.0, (mx - 2) / Math.max(1, width - 4)));
            const next = snapVal(from + f * span);
            if (Math.abs(next - _dragVal) > 0.0001 || !mtsM.dragging) {
                _dragVal = next;
                valueEdited(next);
            }
        }

        // Subtle center detent tick (e.g. 0 st / 100%)
        Rectangle {
            visible: mts.showCenterMark
            width: 2
            height: 9
            radius: 1
            x: Math.round(parent.width / 2 - 1)
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.alpha(Theme.fgSurfaceVariant, 0.45)
        }

        // Active left track
        Rectangle {
            x: 0
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(0, mts.handleX - mts.handleW / 2 - mts.gap)
            height: 5
            radius: 2.5
            color: Theme.primary
            visible: width > 1.5
        }

        // Inactive right track
        Rectangle {
            x: mts.handleX + mts.handleW / 2 + mts.gap
            anchors.verticalCenter: parent.verticalCenter
            width: Math.max(0, parent.width - x)
            height: 5
            radius: 2.5
            color: Theme.alpha(Theme.fgSurface, 0.20)
            visible: width > 1.5
        }

        // Detached vertical pill handle
        Rectangle {
            width: mts.handleW
            height: mts.handleH
            radius: width / 2
            x: mts.handleX - width / 2
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.primary
            Behavior on height { NumberAnimation { duration: 110; easing.type: Easing.OutCubic } }
        }

        MouseArea {
            id: mtsM
            anchors.fill: parent
            hoverEnabled: true
            preventStealing: true
            cursorShape: Qt.PointingHandCursor
            property bool dragging: false
            onPressed: mouse => {
                dragging = true;
                mts.draggingChanged(true);
                mts._dragVal = mts.value;
                mts.applyX(mouse.x);
            }
            onPositionChanged: mouse => {
                if (dragging) mts.applyX(mouse.x);
            }
            onReleased: {
                dragging = false;
                mts.draggingChanged(false);
            }
            onCanceled: {
                dragging = false;
                mts.draggingChanged(false);
            }
        }
    }

    readonly property bool isDnd: Boolean(Core.notifications && Core.notifications.dnd)
    readonly property bool gameModeOn: Boolean(Core.config && Core.config.dockGameMode)
    readonly property bool vizOn: Boolean(Core.config && Core.config.visualizerEnabled)
    readonly property string dockMode: (Core.config && Core.config.dockMode) ? Core.config.dockMode : "popup"

    readonly property bool hasWifi: Boolean(Core.network && Core.network.hasWifi)
    readonly property bool wifiEnabled: Boolean(Core.network && Core.network.wifiEnabled)
    readonly property bool wifiConnected: Boolean(Core.network && Core.network.wifiConnected)
    readonly property string activeSsid: (Core.network && Core.network.activeSsid) ? Core.network.activeSsid : ""
    readonly property int wifiStrength: (Core.network && Core.network.wifiStrength !== undefined) ? Core.network.wifiStrength : 0
    readonly property bool ethConnected: Boolean(Core.network && Core.network.ethernetConnected)
    readonly property var ethernetDevices: (Core.network && Core.network.ethernetDevices) ? Core.network.ethernetDevices : []
    readonly property var primaryEthernet: {
        for (let i = 0; i < ethernetDevices.length; i++) {
            if (ethernetDevices[i].connected) return ethernetDevices[i];
        }
        return ethernetDevices.length > 0 ? ethernetDevices[0] : null;
    }
    readonly property bool wifiScanning: Boolean(Core.network && Core.network.scanning)
    readonly property bool wifiHotspotActive: Boolean(Core.network && Core.network.hotspotActive)
    readonly property string wifiHotspotSsid: (Core.network && Core.network.hotspotSsid) ? Core.network.hotspotSsid : ""
    readonly property string wifiHotspotPassword: (Core.network && Core.network.hotspotPassword) ? Core.network.hotspotPassword : ""
    readonly property string wifiConnectingSsid: (Core.network && Core.network.connectingSsid) ? Core.network.connectingSsid : ""
    readonly property string wifiStatusMsg: (Core.network && Core.network.statusMsg) ? Core.network.statusMsg : ""

    readonly property bool btAvailable: Boolean(Core.bluetooth && Core.bluetooth.available)
    readonly property bool btPowered: Boolean(Core.bluetooth && Core.bluetooth.powered)
    readonly property bool btDiscovering: Boolean(Core.bluetooth && Core.bluetooth.discovering)
    readonly property string btConnectedName: (Core.bluetooth && Core.bluetooth.connectedName) ? Core.bluetooth.connectedName : ""

    readonly property real volume: (Core.audio && Core.audio.volume !== undefined) ? Core.audio.volume : 0
    readonly property bool muted: Boolean(Core.audio && Core.audio.muted)
    readonly property real micVolume: (Core.audio && Core.audio.micVolume !== undefined) ? Core.audio.micVolume : 0
    readonly property bool micMuted: Boolean(Core.audio && Core.audio.micMuted)

    readonly property bool hasBrightness: Boolean(Core.backlight && Core.backlight.available)
    readonly property real brightness: (Core.backlight && Core.backlight.brightness !== undefined) ? Core.backlight.brightness : 1.0

    readonly property bool hasBattery: Boolean(Core.battery && Core.battery.hasBattery)
    readonly property int batteryPercent: (Core.battery && Core.battery.percent !== undefined) ? Core.battery.percent : 100
    readonly property bool batteryCharging: Boolean(Core.battery && Core.battery.charging)

    readonly property bool hasPowerProfiles: Boolean(Core.power && Core.power.available)
    readonly property string powerProfile: (Core.power && Core.power.active) ? Core.power.active : "balanced"
    readonly property string powerProfileLabel: {
        if (powerProfile === "performance") return "Performance";
        if (powerProfile === "power-saver") return "Power Saver";
        return "Balanced";
    }

    function cycleDockMode() {
        const next = dockMode === "popup" ? "always" : (dockMode === "always" ? "off" : "popup");
        Core.dispatch("dock.setMode", { mode: next });
    }

    function openSubPage(page) {
        tooltipDismissed(null, true);
        pageSlideDir = 1;
        activePage = page;
        if (page === "wifi") {
            pwTargetSsid = "";
            pwTargetAp = "";
            syncWifiModel();
            if (wifiEnabled) Core.dispatch("network.scan", {});
        } else if (page === "bluetooth") {
            syncBtModel();
        } else if (page === "audio") {
            syncAudioAppsModel();
        } else if (page === "sounds") {
            Core.dispatch("sound.refreshPacks", {});
        }
        subPageSlideAnim.restart();
    }

    function goBackPage() {
        tooltipDismissed(null, true);
        if (activePage === "bluetooth" && btDiscovering) {
            Core.dispatch("bluetooth.setDiscovery", { on: false });
        }
        pageSlideDir = -1;
        activePage = "";
        mainPageSlideAnim.restart();
    }

    // The Rust sampler only runs while the System page is actually on screen.
    readonly property bool monitoring: activePage === "sysmon" && visible
    onMonitoringChanged: Core.dispatch(monitoring ? "sysmon.start" : "sysmon.stop", {})
    Component.onDestruction: Core.dispatch("sysmon.stop", {})

    onInitialPageChanged: {
        if (initialPage && initialPage.length > 0) {
            openSubPage(initialPage);
        }
    }

    Component.onCompleted: {
        syncWifiModel();
        syncBtModel();
        syncAudioAppsModel();
        if (initialPage && initialPage.length > 0) {
            activePage = initialPage;
        }
        if (monitoring) {
            Core.dispatch("sysmon.start", {});
        }
    }

    // ── Incremental Models for Subpages ──
    ListModel { id: wifiModel }
    ListModel { id: btModel }
    ListModel { id: audioAppsModel }

    property string pwTargetSsid: ""
    property string pwTargetAp: ""
    property bool hotspotBarOpen: false
    property bool audioProfilesExpanded: false
    property string expandedAudioCard: ""
    onWifiHotspotActiveChanged: if (wifiHotspotActive) hotspotBarOpen = false

    function syncWifiModel() {
        const raw = (Core.network && Core.network.networks) ? Core.network.networks : [];
        const list = wifiEnabled ? raw.slice(0, 7) : [];
        const nextKeys = {};
        for (let i = 0; i < list.length; i++) nextKeys[list[i].ssid] = true;
        for (let i = wifiModel.count - 1; i >= 0; i--) {
            if (!nextKeys[wifiModel.get(i).ssid]) wifiModel.remove(i);
        }
        for (let target = 0; target < list.length; target++) {
            const n = list[target];
            let cur = -1;
            for (let j = 0; j < wifiModel.count; j++) {
                if (wifiModel.get(j).ssid === n.ssid) { cur = j; break; }
            }
            if (cur === -1) {
                wifiModel.insert(target, {
                    ssid: n.ssid || "",
                    apPath: n.apPath || "",
                    active: Boolean(n.active),
                    known: Boolean(n.known),
                    strength: Math.round(n.strength || 0),
                    secured: Boolean(n.secured)
                });
            } else {
                if (cur !== target) wifiModel.move(cur, target, 1);
                wifiModel.setProperty(target, "apPath", n.apPath || "");
                wifiModel.setProperty(target, "active", Boolean(n.active));
                wifiModel.setProperty(target, "known", Boolean(n.known));
                wifiModel.setProperty(target, "strength", Math.round(n.strength || 0));
                wifiModel.setProperty(target, "secured", Boolean(n.secured));
            }
        }
    }

    function syncBtModel() {
        const raw = (Core.bluetooth && Core.bluetooth.devices) ? Core.bluetooth.devices : [];
        const list = (btAvailable && btPowered) ? raw.slice(0, 7) : [];
        const nextKeys = {};
        for (let i = 0; i < list.length; i++) nextKeys[list[i].path] = true;
        for (let i = btModel.count - 1; i >= 0; i--) {
            if (!nextKeys[btModel.get(i).path]) btModel.remove(i);
        }
        for (let target = 0; target < list.length; target++) {
            const d = list[target];
            let cur = -1;
            for (let j = 0; j < btModel.count; j++) {
                if (btModel.get(j).path === d.path) { cur = j; break; }
            }
            if (cur === -1) {
                btModel.insert(target, {
                    path: d.path || "",
                    name: d.name || d.address || "Device",
                    connected: Boolean(d.connected),
                    paired: Boolean(d.paired)
                });
            } else {
                if (cur !== target) btModel.move(cur, target, 1);
                btModel.setProperty(target, "name", d.name || d.address || "Device");
                btModel.setProperty(target, "connected", Boolean(d.connected));
                btModel.setProperty(target, "paired", Boolean(d.paired));
            }
        }
    }

    function syncAudioAppsModel() {
        const raw = (Core.audio && Core.audio.appStreams) ? Core.audio.appStreams : [];
        const list = raw.slice(0, 6);
        const nextIds = {};
        for (let i = 0; i < list.length; i++) nextIds[list[i].index] = true;
        for (let i = audioAppsModel.count - 1; i >= 0; i--) {
            if (!nextIds[audioAppsModel.get(i).streamIndex]) audioAppsModel.remove(i);
        }
        for (let target = 0; target < list.length; target++) {
            const a = list[target];
            let cur = -1;
            for (let j = target; j < audioAppsModel.count; j++) {
                if (audioAppsModel.get(j).streamIndex === a.index) { cur = j; break; }
            }
            if (cur === -1) {
                audioAppsModel.insert(target, {
                    streamIndex: a.index,
                    name: a.name || "Audio stream",
                    muted: Boolean(a.muted),
                    volume: Number(a.volume || 0)
                });
            } else {
                if (cur !== target) audioAppsModel.move(cur, target, 1);
                const row = audioAppsModel.get(target);
                if (row.name !== (a.name || "Audio stream")) audioAppsModel.setProperty(target, "name", a.name || "Audio stream");
                if (row.muted !== Boolean(a.muted)) audioAppsModel.setProperty(target, "muted", Boolean(a.muted));
                if (Math.abs(row.volume - Number(a.volume || 0)) > 0.002) {
                    audioAppsModel.setProperty(target, "volume", Number(a.volume || 0));
                }
            }
        }
    }

    Connections {
        target: Core
        function onNetworkChanged() { qsRoot.syncWifiModel(); }
        function onBluetoothChanged() { qsRoot.syncBtModel(); }
        function onAudioChanged() { qsRoot.syncAudioAppsModel(); }
    }

    ParallelAnimation {
        id: mainPageSlideAnim
        NumberAnimation { target: mainPageSlide; property: "x"; from: qsRoot.pageSlideDir * 28; to: 0; duration: 210; easing.type: Easing.OutCubic }
        NumberAnimation { target: mainCol; property: "opacity"; from: 0.0; to: 1.0; duration: 170; easing.type: Easing.OutQuad }
    }

    ParallelAnimation {
        id: subPageSlideAnim
        NumberAnimation { target: subPageSlide; property: "x"; from: qsRoot.pageSlideDir * 28; to: 0; duration: 210; easing.type: Easing.OutCubic }
        NumberAnimation { target: subPageCol; property: "opacity"; from: 0.0; to: 1.0; duration: 170; easing.type: Easing.OutQuad }
    }

    // Reusable header icon button with matching VectorIcon & floating tooltip
    component HeaderIconBtn: Rectangle {
        id: hBtn
        property string iconName: ""
        property string tip: ""
        signal triggered()
        Layout.preferredWidth: 32
        Layout.preferredHeight: 32
        radius: 16
        color: hM.containsMouse ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
        scale: hM.pressed ? 0.90 : 1.0
        Behavior on color { ColorAnimation { duration: Motion.fast } }
        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
        onVisibleChanged: if (!visible) qsRoot.tooltipDismissed(hBtn, false)

        VectorIcon {
            anchors.centerIn: parent
            name: hBtn.iconName
            iconSize: 17
            color: Theme.fgSurface
        }
        MouseArea {
            id: hM
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onContainsMouseChanged: {
                if (containsMouse) {
                    Core.playSound("hover", 0);
                    if (hBtn.tip.length > 0) qsRoot.tooltipRequested(hBtn, hBtn.tip);
                } else {
                    qsRoot.tooltipDismissed(hBtn, false);
                }
            }
            onClicked: {
                qsRoot.tooltipDismissed(hBtn, true);
                Core.playSound("tileClick", 0);
                hBtn.triggered();
            }
        }
    }

    // =========================================================================
    // PAGE 1: Main Quick Settings Control Center
    // =========================================================================
    ColumnLayout {
        id: mainCol
        visible: qsRoot.activePage === ""
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 16
        spacing: 11
        transform: Translate { id: mainPageSlide; x: 0 }

        // Top action header: Tools & customization (Settings, SysMon, Wallpapers, Edit tiles) | Session (Lock, Power)
        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            z: 20

            HeaderIconBtn {
                iconName: "settings"
                tip: "Settings"
                onTriggered: qsRoot.openSettings("")
            }
            HeaderIconBtn {
                iconName: "sysmon"
                tip: "System monitor"
                onTriggered: qsRoot.openSubPage("sysmon")
            }
            HeaderIconBtn {
                iconName: "wallpaper"
                tip: "Wallpapers"
                onTriggered: qsRoot.openOverlay("wallpapers")
            }
            HeaderIconBtn {
                iconName: "customize"
                tip: "Edit tiles"
                onTriggered: {
                    editTilesPage.loadFromConfig();
                    qsRoot.openSubPage("edit");
                }
            }

            Item { Layout.fillWidth: true }

            HeaderIconBtn {
                iconName: "lock"
                tip: "Lock screen"
                onTriggered: {
                    qsRoot.requestClose();
                    Core.dispatch("session.lock", {});
                }
            }

            Rectangle {
                id: pwrHdrBtn
                Layout.preferredHeight: 32
                Layout.preferredWidth: pwrHdrRow.implicitWidth + 14
                radius: 16
                color: pwrHdrM.containsMouse ? Theme.surfaceContainerHighest : Theme.alpha(Theme.surfaceContainerHighest, 0.0)
                scale: pwrHdrM.pressed ? 0.92 : 1.0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                RowLayout {
                    id: pwrHdrRow
                    anchors.centerIn: parent
                    spacing: 4
                    VectorIcon { name: "power"; iconSize: 16; color: Theme.fgSurface }
                    VectorIcon { name: "chevronDown"; iconSize: 11; color: Theme.fgSurfaceVariant }
                }

                MouseArea {
                    id: pwrHdrM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onContainsMouseChanged: {
                        if (containsMouse) {
                            Core.playSound("hover", 0);
                            qsRoot.tooltipRequested(pwrHdrBtn, "Power menu");
                        } else {
                            qsRoot.tooltipDismissed(pwrHdrBtn, false);
                        }
                    }
                    onClicked: {
                        qsRoot.tooltipDismissed(pwrHdrBtn, true);
                        Core.playSound("tileClick", 0);
                        qsRoot.openOverlay("session");
                    }
                }
            }
        }

        // Brightness slider + Dark/Light crescent moon companion button
        RowLayout {
            visible: qsRoot.hasBrightness
            Layout.fillWidth: true
            spacing: 8

            A17Slider {
                iconName: "brightness"
                value: qsRoot.brightness
                onValueEdited: v => Core.dispatch("backlight.set", { value: v })
            }

            Rectangle {
                id: darkCircleBtn
                Layout.preferredWidth: 34
                Layout.preferredHeight: 34
                radius: 17
                color: qsRoot.isDark ? Theme.primaryContainer : Theme.surfaceContainerHigh
                scale: nightM.pressed ? 0.90 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "themeSwitch"
                    iconSize: 16
                    stateDark: qsRoot.isDark
                    color: qsRoot.isDark ? Theme.fgPrimaryContainer : Theme.fgSurface
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }

                MouseArea {
                    id: nightM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onContainsMouseChanged: {
                        if (containsMouse) {
                            Core.playSound("hover", 0);
                            qsRoot.tooltipRequested(darkCircleBtn, qsRoot.isDark ? "Switch to light mode" : "Switch to dark mode");
                        } else {
                            qsRoot.tooltipDismissed(darkCircleBtn, false);
                        }
                    }
                    onClicked: {
                        const nextDark = !qsRoot.isDark;
                        Core.dispatch("theme.toggleDark", {});
                        Core.playSound("toggleSwitch", nextDark ? 1.0 : 0.0);
                    }
                }
            }
        }

        // Volume slider + optional rescued Dark/Light button (desktop) + Audio mixer button
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            A17Slider {
                iconName: "volume"
                value: qsRoot.volume
                muted: qsRoot.muted
                onValueEdited: v => Core.dispatch("audio.setVolume", { value: v })
            }

            Rectangle {
                id: darkCircleBtnDesktop
                visible: !qsRoot.hasBrightness
                Layout.preferredWidth: 34
                Layout.preferredHeight: 34
                radius: 17
                color: qsRoot.isDark ? Theme.primaryContainer : Theme.surfaceContainerHigh
                scale: nightDeskM.pressed ? 0.90 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "themeSwitch"
                    iconSize: 16
                    stateDark: qsRoot.isDark
                    color: qsRoot.isDark ? Theme.fgPrimaryContainer : Theme.fgSurface
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                }

                MouseArea {
                    id: nightDeskM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onContainsMouseChanged: {
                        if (containsMouse) {
                            Core.playSound("hover", 0);
                            qsRoot.tooltipRequested(darkCircleBtnDesktop, qsRoot.isDark ? "Switch to light mode" : "Switch to dark mode");
                        } else {
                            qsRoot.tooltipDismissed(darkCircleBtnDesktop, false);
                        }
                    }
                    onClicked: {
                        const nextDark = !qsRoot.isDark;
                        Core.dispatch("theme.toggleDark", {});
                        Core.playSound("toggleSwitch", nextDark ? 1.0 : 0.0);
                    }
                }
            }

            Rectangle {
                id: mixCircleBtn
                Layout.preferredWidth: 34
                Layout.preferredHeight: 34
                radius: 17
                color: mixM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: mixM.pressed ? 0.90 : 1.0
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "settings"
                    iconSize: 16
                    color: Theme.fgSurface
                }

                MouseArea {
                    id: mixM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onContainsMouseChanged: {
                        if (containsMouse) {
                            Core.playSound("hover", 0);
                            qsRoot.tooltipRequested(mixCircleBtn, "Audio mixer");
                        } else {
                            qsRoot.tooltipDismissed(mixCircleBtn, false);
                        }
                    }
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        qsRoot.openSubPage("audio");
                    }
                }
            }
        }

        // 4-Column Dynamic Quick Settings Tile Grid (supports 1x1 compact & 2x1 wide tiles)
        Item {
            id: dynamicQsGrid
            Layout.fillWidth: true
            readonly property real gap: 10
            readonly property real rowH: 58
            readonly property real colW: (width - gap * 3) / 4
            Layout.preferredHeight: qsRoot.packedQsTiles.rows * rowH + Math.max(0, qsRoot.packedQsTiles.rows - 1) * gap

            Repeater {
                model: qsRoot.qsTileOrder
                delegate: Item {
                    id: dynSlot
                    required property string modelData
                    readonly property var info: qsRoot.packedQsTiles.map[modelData] || null
                    visible: info !== null
                    readonly property bool isWide: info ? info.span >= 2 : true
                    readonly property real tileW: info ? (info.span * dynamicQsGrid.colW + (info.span - 1) * dynamicQsGrid.gap) : 0

                    x: info ? info.col * (dynamicQsGrid.colW + dynamicQsGrid.gap) : 0
                    y: info ? info.row * (dynamicQsGrid.rowH + dynamicQsGrid.gap) : 0
                    width: tileW
                    height: dynamicQsGrid.rowH

                    Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 } }
                    Behavior on y { SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 } }
                    Behavior on width { SpringAnimation { spring: Motion.spatialSpring; damping: 0.72; epsilon: 0.4 } }

                    readonly property bool isPlugin: modelData.startsWith("plugin:")
                    readonly property var pTile: isPlugin ? qsRoot.pluginQsTileSpec(modelData) : null
                    readonly property string iconName: {
                        if (isPlugin) return "plugin";
                        if (modelData === "wifi") return qsRoot.hasWifi ? "wifi" : "ethernet";
                        if (modelData === "bluetooth") return "bluetooth";
                        if (modelData === "mic") return "mic";
                        if (modelData === "theme") return "themeSwitch";
                        if (modelData === "nightlight") return "moon";
                        if (modelData === "dnd") return "bell";
                        if (modelData === "ppd") return "powerProfile";
                        if (modelData === "audio") return "volume";
                        if (modelData === "sounds") return "sounds";
                        if (modelData === "gamemode") return "gamemode";
                        if (modelData === "screenshot") return "screenshot";
                        return "visualizer";
                    }
                    readonly property bool isActive: {
                        if (isPlugin) return Boolean(pTile && pTile.data && pTile.data.active !== undefined ? pTile.data.active : true);
                        if (modelData === "wifi") return qsRoot.hasWifi ? qsRoot.wifiEnabled : qsRoot.ethConnected;
                        if (modelData === "bluetooth") return qsRoot.btPowered;
                        if (modelData === "mic") return !qsRoot.micMuted;
                        if (modelData === "theme") return qsRoot.isDark;
                        if (modelData === "nightlight") return qsRoot.nightLightOn;
                        if (modelData === "dnd") return qsRoot.isDnd;
                        if (modelData === "ppd") return qsRoot.powerProfile !== "balanced";
                        if (modelData === "audio") return !qsRoot.muted;
                        if (modelData === "sounds") return qsRoot.soundsOn;
                        if (modelData === "gamemode") return qsRoot.gameModeOn;
                        if (modelData === "screenshot") return qsRoot.screenshotInstant;
                        return qsRoot.vizOn;
                    }
                    readonly property string tileLabel: {
                        if (isPlugin) return pTile ? pTile.name : modelData;
                        if (modelData === "wifi") return qsRoot.hasWifi ? "Wi-Fi" : "Ethernet";
                        if (modelData === "bluetooth") return "Bluetooth";
                        if (modelData === "mic") return "Microphone";
                        if (modelData === "theme") return qsRoot.isDark ? "Dark theme" : "Light theme";
                        if (modelData === "nightlight") return "Night Light";
                        if (modelData === "dnd") return "Do Not Disturb";
                        if (modelData === "ppd") return "Power";
                        if (modelData === "audio") return "Sound";
                        if (modelData === "sounds") return "Shell Sounds";
                        if (modelData === "gamemode") return "Game Mode";
                        if (modelData === "screenshot") return "Screen capture";
                        return "Visualizer";
                    }
                    readonly property string tileSublabel: {
                        if (isPlugin) {
                            if (pTile && pTile.data && pTile.data.sublabel) return String(pTile.data.sublabel);
                            return (pTile && pTile.style === "menu") ? "Configure" : "";
                        }
                        if (modelData === "wifi") return qsRoot.hasWifi ? (qsRoot.wifiConnected ? qsRoot.activeSsid : (qsRoot.wifiEnabled ? "Networks available" : "Off")) : (qsRoot.ethConnected ? ((qsRoot.primaryEthernet && qsRoot.primaryEthernet.connection) ? qsRoot.primaryEthernet.connection : "Connected") : "Disconnected");
                        if (modelData === "bluetooth") return !qsRoot.btAvailable ? "Unavailable" : (qsRoot.btPowered ? (qsRoot.btConnectedName || "On") : "Off");
                        if (modelData === "mic") return qsRoot.micMuted ? "Muted" : "Active";
                        if (modelData === "nightlight") return qsRoot.nightLightOn ? (qsRoot.nightLightTemp + "K") : "Off";
                        if (modelData === "dnd") return qsRoot.isDnd ? "Notifications muted" : "Notifications on";
                        if (modelData === "ppd") return qsRoot.powerProfileLabel;
                        if (modelData === "audio") return qsRoot.muted ? "Muted" : (Math.round(qsRoot.volume * 100) + "%");
                        if (modelData === "sounds") return qsRoot.soundsOn ? (qsRoot.soundsProfileLabel + " · " + Math.round(qsRoot.soundsVolume * 100) + "%") : "Off";
                        if (modelData === "gamemode") return qsRoot.gameModeOn ? "Dock suppressed" : "Off";
                        if (modelData === "screenshot") return qsRoot.screenshotInstant
                            ? (qsRoot.screenshotCopyClip ? "Instant · save & copy" : "Instant · save")
                            : (qsRoot.screenshotDelaySec > 0 ? ("Region · " + qsRoot.screenshotDelaySec + "s delay") : "Region & full");
                        if (modelData === "visualizer") return qsRoot.vizOn ? "Top bar bars" : "Off";
                        return "";
                    }
                    readonly property bool isSplit: (isPlugin && Boolean(pTile && (pTile.style === "menu" || pTile.menuEntryUrl.length > 0)))
                        || modelData === "wifi" || modelData === "bluetooth" || modelData === "audio" || modelData === "nightlight" || modelData === "sounds" || modelData === "screenshot"

                    function triggerToggle() {
                        if (isPlugin && pTile) {
                            if (pTile.onToggle && pTile.onToggle.length > 0) {
                                Core.dispatch("plugin.run", { pluginId: pTile.pluginId, instanceId: modelData, args: pTile.onToggle });
                            } else if (pTile.menuEntryUrl.length > 0) {
                                qsRoot.openSubPage(modelData);
                            }
                            return;
                        }
                        if (modelData === "wifi") { if (qsRoot.hasWifi) Core.dispatch("network.toggleWifi", {}); else if (qsRoot.primaryEthernet) Core.dispatch("network.toggleEthernet", { device: qsRoot.primaryEthernet.device, connected: Boolean(qsRoot.primaryEthernet.connected) }); }
                        else if (modelData === "bluetooth") Core.dispatch("bluetooth.togglePower", {});
                        else if (modelData === "mic") Core.dispatch("audio.toggleMicMute", {});
                        else if (modelData === "theme") Core.dispatch("theme.toggleDark", {});
                        else if (modelData === "nightlight") Core.dispatch("nightlight.setEnabled", { enabled: !qsRoot.nightLightOn });
                        else if (modelData === "dnd") Core.dispatch("notifications.toggleDnd", {});
                        else if (modelData === "ppd") Core.dispatch("power.cycle", {});
                        else if (modelData === "audio") Core.dispatch("audio.toggleMute", {});
                        else if (modelData === "sounds") Core.dispatch("sound.setEnabled", { enabled: !qsRoot.soundsOn });
                        else if (modelData === "gamemode") Core.dispatch("dock.toggleGameMode", {});
                        else if (modelData === "screenshot") qsRoot.requestCapture("screenshot");
                        else if (modelData === "visualizer") Core.dispatch("media.setVisualizer", { enabled: !qsRoot.vizOn });
                    }

                    // Wide (2x1): full SplitTile or WideTile
                    SplitTile {
                        visible: dynSlot.isWide && dynSlot.isSplit
                        anchors.fill: parent
                        iconName: dynSlot.iconName
                        iconEnabled: dynSlot.modelData === "sounds" ? qsRoot.soundsOn : qsRoot.wifiEnabled
                        iconConnected: dynSlot.modelData === "bluetooth" ? qsRoot.btConnectedName.length > 0 : qsRoot.wifiConnected
                        iconStrength: qsRoot.wifiStrength
                        iconPowered: qsRoot.btPowered
                        iconVolume: qsRoot.volume
                        iconMuted: qsRoot.muted
                        label: dynSlot.tileLabel
                        sublabel: dynSlot.tileSublabel
                        active: dynSlot.isActive
                        onToggleClicked: dynSlot.triggerToggle()
                        onMenuClicked: qsRoot.openSubPage(dynSlot.modelData)
                    }

                    WideTile {
                        visible: dynSlot.isWide && !dynSlot.isSplit
                        anchors.fill: parent
                        iconName: dynSlot.iconName
                        iconMuted: qsRoot.micMuted
                        iconDark: qsRoot.isDark
                        iconDnd: qsRoot.isDnd
                        iconMode: qsRoot.powerProfile
                        label: dynSlot.tileLabel
                        sublabel: dynSlot.tileSublabel
                        active: dynSlot.isActive
                        onClicked: dynSlot.triggerToggle()
                    }

                    // Compact (1x1): circular icon pill morphing to squircle when active
                    Rectangle {
                        visible: !dynSlot.isWide
                        anchors.fill: parent
                        radius: dynSlot.isActive ? 18 : (height / 2)
                        color: dynSlot.isActive ? Theme.primaryContainer : Theme.surfaceContainerHigh
                        scale: compactM.pressed ? 0.92 : 1.0
                        Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping; epsilon: 0.4 } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: Theme.alpha(Theme.fgSurface, 0.08)
                            opacity: compactM.containsMouse ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast } }
                        }

                        VectorIcon {
                            anchors.centerIn: parent
                            name: dynSlot.iconName
                            iconSize: 18
                            color: dynSlot.isActive ? Theme.fgPrimaryContainer : Theme.fgSurface
                            stateEnabled: dynSlot.modelData === "sounds" ? qsRoot.soundsOn : qsRoot.wifiEnabled
                            stateConnected: dynSlot.modelData === "bluetooth" ? qsRoot.btConnectedName.length > 0 : qsRoot.wifiConnected
                            stateStrength: qsRoot.wifiStrength
                            statePowered: qsRoot.btPowered
                            stateVolume: qsRoot.volume
                            stateMuted: dynSlot.modelData === "mic" ? qsRoot.micMuted : qsRoot.muted
                            stateDark: qsRoot.isDark
                            stateDnd: qsRoot.isDnd
                            stateMode: qsRoot.powerProfile
                        }

                        MouseArea {
                            id: compactM
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            cursorShape: Qt.PointingHandCursor
                            onContainsMouseChanged: {
                                if (containsMouse) {
                                    Core.playSound("hover", 0);
                                    qsRoot.tooltipRequested(parent, dynSlot.tileLabel);
                                } else {
                                    qsRoot.tooltipDismissed(parent, false);
                                }
                            }
                            onClicked: mouse => {
                                qsRoot.tooltipDismissed(parent, true);
                                if (mouse.button === Qt.RightButton && dynSlot.isSplit) {
                                    Core.playSound("tileClick", 0);
                                    qsRoot.openSubPage(dynSlot.modelData);
                                } else {
                                    const nextOn = !dynSlot.isActive;
                                    dynSlot.triggerToggle();
                                    Core.playSound("toggleSwitch", nextOn ? 1.0 : 0.0);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Subtle footer readout (Compositor · Battery + live PSS)
        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: 2

            Text {
                text: ((Core.umbriel && Core.umbriel.compositorName) ? String(Core.umbriel.compositorName) : "Umbriel")
                    + " · "
                    + (qsRoot.hasBattery
                        ? ((qsRoot.batteryCharging ? "Charging " : "Battery ") + qsRoot.batteryPercent + "%")
                        : "Desktop")
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontSans
                font.pixelSize: 10
                font.weight: Font.Medium
            }

            Item { Layout.fillWidth: true }

            Text {
                text: {
                    const p = (Core.stats && Core.stats.pss) ? Core.stats.pss : 0;
                    return p > 0 ? ("PSS " + p.toFixed(1) + " MiB") : "Expressive v2";
                }
                color: Theme.fgSurfaceVariant
                font.family: Theme.fontMono
                font.pixelSize: 10
            }
        }
    }

    // =========================================================================
    // PAGE 3: A17 Edit Tiles Page (Rearrange, Resize 1x1/2x1, Add/Remove, Undo)
    // =========================================================================
    QsEditTilesPage {
        id: editTilesPage
        qs: qsRoot
        visible: qsRoot.activePage === "edit"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 16
        onRequestBack: qsRoot.goBackPage()
    }

    // =========================================================================
    // PAGE 2: Inline Subpages (Wi-Fi, Bluetooth, Audio)
    // =========================================================================
    ColumnLayout {
        id: subPageCol
        visible: qsRoot.activePage !== "" && qsRoot.activePage !== "edit"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 16
        spacing: 12
        transform: Translate { id: subPageSlide; x: 0 }

        // Subpage Header: [ <- ]  Title   [ Scan ] [ Power Toggle ]
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Rectangle {
                Layout.preferredWidth: 32
                Layout.preferredHeight: 32
                radius: 16
                color: backM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: backM.pressed ? 0.90 : 1.0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "arrowLeft"
                    iconSize: 16
                    color: Theme.fgSurface
                }

                MouseArea {
                    id: backM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        qsRoot.goBackPage();
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                text: {
                    if (qsRoot.activePage.startsWith("plugin:")) {
                        const pt = qsRoot.pluginQsTileSpec(qsRoot.activePage);
                        return pt ? pt.name : "Plugin";
                    }
                    if (qsRoot.activePage === "wifi") return qsRoot.hasWifi ? "Wi-Fi" : "Ethernet";
                    if (qsRoot.activePage === "bluetooth") return "Bluetooth";
                    if (qsRoot.activePage === "nightlight") return "Night Light";
                    if (qsRoot.activePage === "sounds") return "Shell Sounds";
                    if (qsRoot.activePage === "screenshot") return "Screen capture";
                    if (qsRoot.activePage === "sysmon") return "System";
                    return "Sound & Mixer";
                }
                color: qsRoot.activePage === "sysmon" ? Theme.primary : Theme.fgSurface
                font.family: Theme.fontSans
                font.pixelSize: 15
                font.weight: Font.DemiBold
            }

            // Scan / refresh button for Wi-Fi / Bluetooth / Shell Sounds
            Rectangle {
                visible: (qsRoot.activePage === "wifi" && qsRoot.hasWifi && qsRoot.wifiEnabled)
                    || (qsRoot.activePage === "bluetooth" && qsRoot.btAvailable && qsRoot.btPowered)
                    || qsRoot.activePage === "sounds"
                Layout.preferredWidth: 32
                Layout.preferredHeight: 32
                radius: 16
                color: scanM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                scale: scanM.pressed ? 0.90 : 1.0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                VectorIcon {
                    anchors.centerIn: parent
                    name: "refresh"
                    iconSize: 15
                    color: (qsRoot.wifiScanning || qsRoot.btDiscovering) ? Theme.primary : Theme.fgSurface

                    RotationAnimation on rotation {
                        from: 0; to: 360
                        duration: 900
                        loops: Animation.Infinite
                        running: (qsRoot.activePage === "wifi" && qsRoot.wifiScanning)
                            || (qsRoot.activePage === "bluetooth" && qsRoot.btDiscovering)
                    }
                }

                MouseArea {
                    id: scanM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onEntered: Core.playSound("hover", 0)
                    onClicked: {
                        Core.playSound("tileClick", 0);
                        if (qsRoot.activePage === "wifi") Core.dispatch("network.scan", {});
                        else if (qsRoot.activePage === "sounds") Core.dispatch("sound.refreshPacks", {});
                        else Core.dispatch("bluetooth.setDiscovery", { on: !qsRoot.btDiscovering });
                    }
                }
            }

            // Hotspot toggle button on Wi-Fi subpage
            Rectangle {
                id: hotspotHdrBtn
                visible: qsRoot.activePage === "wifi" && qsRoot.hasWifi && qsRoot.wifiEnabled
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                radius: 15
                color: (qsRoot.wifiHotspotActive || qsRoot.hotspotBarOpen)
                    ? Theme.primaryContainer
                    : (hsHdrM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                scale: hsHdrM.pressed ? 0.90 : 1.0
                Behavior on color { ColorAnimation { duration: Motion.fast } }
                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                Text {
                    anchors.centerIn: parent
                    text: "󰀃"
                    color: (qsRoot.wifiHotspotActive || qsRoot.hotspotBarOpen) ? Theme.fgPrimaryContainer : Theme.fgSurface
                    font.family: Theme.fontMono
                    font.pixelSize: 15
                }

                MouseArea {
                    id: hsHdrM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onContainsMouseChanged: {
                        if (containsMouse) qsRoot.tooltipRequested(hotspotHdrBtn, qsRoot.wifiHotspotActive ? "Hotspot active" : "Create hotspot");
                        else qsRoot.tooltipDismissed(hotspotHdrBtn, false);
                    }
                    onClicked: {
                        qsRoot.tooltipDismissed(hotspotHdrBtn, true);
                        if (qsRoot.wifiHotspotActive) {
                            Core.dispatch("network.stopHotspot", {});
                        } else {
                            qsRoot.pwTargetSsid = "";
                            qsRoot.hotspotBarOpen = !qsRoot.hotspotBarOpen;
                            if (qsRoot.hotspotBarOpen) hotspotSsidInput.forceActiveFocus();
                        }
                    }
                }
            }

            // Power toggle pill for Wi-Fi / Bluetooth / Night Light / Shell Sounds
            Rectangle {
                visible: (qsRoot.activePage === "wifi" && qsRoot.hasWifi)
                    || (qsRoot.activePage === "bluetooth" && qsRoot.btAvailable)
                    || qsRoot.activePage === "nightlight"
                    || qsRoot.activePage === "sounds"
                readonly property bool isOn: qsRoot.activePage === "wifi"
                    ? qsRoot.wifiEnabled
                    : (qsRoot.activePage === "nightlight" ? qsRoot.nightLightOn
                        : (qsRoot.activePage === "sounds" ? qsRoot.soundsOn : qsRoot.btPowered))
                Layout.preferredWidth: 46
                Layout.preferredHeight: 26
                radius: 13
                color: isOn ? Theme.primary : Theme.surfaceContainerHighest
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Rectangle {
                    width: 20
                    height: 20
                    radius: 10
                    anchors.verticalCenter: parent.verticalCenter
                    x: parent.isOn ? (parent.width - width - 3) : 3
                    color: parent.isOn ? Theme.fgPrimary : Theme.fgSurfaceVariant
                    Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        const nextOn = !parent.isOn;
                        if (qsRoot.activePage === "wifi") Core.dispatch("network.toggleWifi", {});
                        else if (qsRoot.activePage === "nightlight") Core.dispatch("nightlight.apply", { enabled: !qsRoot.nightLightOn, temp: qsRoot.nightLightTemp });
                        else if (qsRoot.activePage === "sounds") Core.dispatch("sound.setEnabled", { enabled: !qsRoot.soundsOn });
                        else Core.dispatch("bluetooth.togglePower", {});
                        Core.playSound("toggleSwitch", nextOn ? 1.0 : 0.0);
                    }
                }
            }
        }

        // ── Wi-Fi Subpage ──
        ColumnLayout {
            visible: qsRoot.activePage === "wifi"
            Layout.fillWidth: true
            spacing: 6

            // Active Wi-Fi Hotspot status card
            Rectangle {
                id: wifiHotspotActiveCard
                readonly property bool shown: qsRoot.wifiHotspotActive
                property bool showPassword: false
                onShownChanged: if (!shown) showPassword = false
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                Layout.fillWidth: true
                Layout.preferredHeight: shown ? 54 : 0
                clip: true
                radius: 18
                color: Theme.primaryContainer

                Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 10
                    spacing: 8

                    Text {
                        text: "󰀃"
                        color: Theme.fgPrimaryContainer
                        font.family: Theme.fontMono
                        font.pixelSize: 18
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 1
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: "Hotspot · " + (qsRoot.wifiHotspotSsid.length > 0 ? qsRoot.wifiHotspotSsid : "Active")
                            color: Theme.fgPrimaryContainer
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: qsRoot.wifiHotspotPassword.length > 0
                                ? ("Password: " + (wifiHotspotActiveCard.showPassword ? qsRoot.wifiHotspotPassword : "••••••••"))
                                : "Open hotspot"
                            color: Theme.alpha(Theme.fgPrimaryContainer, 0.8)
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }

                    Rectangle {
                        visible: qsRoot.wifiHotspotPassword.length > 0
                        Layout.preferredWidth: 28
                        Layout.preferredHeight: 28
                        radius: 14
                        color: hsRevealM.containsMouse ? Theme.alpha(Theme.fgPrimaryContainer, 0.22) : Theme.alpha(Theme.fgPrimaryContainer, 0.12)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Text {
                            anchors.centerIn: parent
                            text: wifiHotspotActiveCard.showPassword ? "󰈉" : "󰈈"
                            color: Theme.fgPrimaryContainer
                            font.family: Theme.fontMono
                            font.pixelSize: 14
                        }
                        MouseArea {
                            id: hsRevealM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: wifiHotspotActiveCard.showPassword = !wifiHotspotActiveCard.showPassword
                        }
                    }

                    Rectangle {
                        Layout.preferredWidth: stopHsText.implicitWidth + 20
                        Layout.preferredHeight: 28
                        radius: 14
                        color: Theme.alpha(Theme.fgPrimaryContainer, 0.14)
                        Rectangle {
                            anchors.fill: parent
                            radius: parent.radius
                            color: Theme.primary
                            opacity: stopHsM.containsMouse ? 1.0 : 0.0
                            Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }
                        }
                        Text {
                            id: stopHsText
                            anchors.centerIn: parent
                            text: "Stop"
                            color: stopHsM.containsMouse ? Theme.fgPrimary : Theme.fgPrimaryContainer
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            id: stopHsM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Core.dispatch("network.stopHotspot", {})
                        }
                    }
                }
            }

            // Inline Wi-Fi Hotspot creation bar
            Rectangle {
                id: wifiHotspotBar
                readonly property bool shown: qsRoot.hotspotBarOpen && !qsRoot.wifiHotspotActive
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                Layout.fillWidth: true
                Layout.preferredHeight: shown ? (wifiHotspotCol.implicitHeight + 20) : 0
                clip: true
                radius: 18
                color: Theme.surfaceContainerHigh
                border.width: 1.5
                border.color: Theme.primary

                Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

                ColumnLayout {
                    id: wifiHotspotCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 10
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        Text {
                            text: "󰀃"
                            color: Theme.primary
                            font.family: Theme.fontMono
                            font.pixelSize: 14
                        }
                        Text {
                            Layout.fillWidth: true
                            text: "Create Wi-Fi hotspot"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Rectangle {
                            Layout.preferredWidth: 22
                            Layout.preferredHeight: 22
                            radius: 11
                            color: hsCloseM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                            Text { anchors.centerIn: parent; text: "󰅖"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 12 }
                            MouseArea {
                                id: hsCloseM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: qsRoot.hotspotBarOpen = false
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 32
                        radius: 16
                        color: Theme.surfaceContainer
                        TextInput {
                            id: hotspotSsidInput
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            verticalAlignment: TextInput.AlignVCenter
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            clip: true
                            Keys.onReturnPressed: hotspotPwInput.forceActiveFocus()
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                visible: hotspotSsidInput.text.length === 0
                                text: "Network name (optional)"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Rectangle {
                            id: hotspotPwBox
                            Layout.fillWidth: true
                            Layout.preferredHeight: 32
                            radius: 16
                            color: Theme.surfaceContainer
                            property bool showPw: false
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 4
                                spacing: 4
                                TextInput {
                                    id: hotspotPwInput
                                    Layout.fillWidth: true
                                    verticalAlignment: TextInput.AlignVCenter
                                    echoMode: hotspotPwBox.showPw ? TextInput.Normal : TextInput.Password
                                    color: Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 12
                                    clip: true
                                    Keys.onReturnPressed: {
                                        Core.dispatch("network.startHotspot", {
                                            ssid: hotspotSsidInput.text,
                                            password: hotspotPwInput.text
                                        });
                                        qsRoot.hotspotBarOpen = false;
                                    }
                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        visible: hotspotPwInput.text.length === 0
                                        text: "Password (8+ chars, optional)"
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                    }
                                }
                                Rectangle {
                                    Layout.preferredWidth: 24
                                    Layout.preferredHeight: 24
                                    radius: 12
                                    color: hsPwEyeM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                                    Text {
                                        anchors.centerIn: parent
                                        text: hotspotPwBox.showPw ? "󰈉" : "󰈈"
                                        color: Theme.fgSurfaceVariant
                                        font.family: Theme.fontMono
                                        font.pixelSize: 13
                                    }
                                    MouseArea {
                                        id: hsPwEyeM
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: hotspotPwBox.showPw = !hotspotPwBox.showPw
                                    }
                                }
                            }
                        }

                        Rectangle {
                            Layout.preferredWidth: startHsLabel.implicitWidth + 24
                            Layout.preferredHeight: 32
                            radius: 16
                            color: Theme.primary
                            scale: startHsM.pressed ? 0.94 : 1.0
                            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                            Text {
                                id: startHsLabel
                                anchors.centerIn: parent
                                text: "Start"
                                color: Theme.fgPrimary
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }
                            MouseArea {
                                id: startHsM
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    Core.dispatch("network.startHotspot", {
                                        ssid: hotspotSsidInput.text,
                                        password: hotspotPwInput.text
                                    });
                                    qsRoot.hotspotBarOpen = false;
                                }
                            }
                        }
                    }
                }
            }

            // Status banner (errors only)
            Rectangle {
                readonly property bool shown: qsRoot.wifiStatusMsg.length > 0 && qsRoot.wifiConnectingSsid.length === 0
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                Layout.fillWidth: true
                Layout.preferredHeight: shown ? 30 : 0
                clip: true
                radius: 15
                color: Theme.alpha(Theme.error, 0.22)
                border.width: 1
                border.color: Theme.alpha(Theme.error, 0.5)

                Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
                Behavior on opacity { NumberAnimation { duration: Motion.fast; easing.type: Easing.OutCubic } }

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    spacing: 8
                    Text { text: "󰀪"; color: Theme.error; font.family: Theme.fontMono; font.pixelSize: 12 }
                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: qsRoot.wifiStatusMsg
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                }
            }

            Rectangle {
                id: pwPromptBox
                readonly property bool shown: qsRoot.pwTargetSsid.length > 0
                visible: opacity > 0.01
                opacity: shown ? 1.0 : 0.0
                Layout.fillWidth: true
                Layout.preferredHeight: shown ? (pwCol.implicitHeight + 20) : 0
                clip: true
                radius: 18
                color: Theme.surfaceContainerHigh
                border.width: 1.5
                border.color: Theme.primary

                Behavior on Layout.preferredHeight { SpringAnimation { spring: Motion.morphSpring; damping: 0.78; epsilon: 0.5 } }
                Behavior on opacity { NumberAnimation { duration: Motion.fast } }

                ColumnLayout {
                    id: pwCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 10
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: "Connect to " + qsRoot.pwTargetSsid
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Rectangle {
                            Layout.preferredWidth: 22
                            Layout.preferredHeight: 22
                            radius: 11
                            color: pwCloseM.containsMouse ? Theme.surfaceContainerHighest : "transparent"
                            VectorIcon { anchors.centerIn: parent; name: "close"; iconSize: 12; color: Theme.fgSurfaceVariant }
                            MouseArea {
                                id: pwCloseM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: qsRoot.pwTargetSsid = ""
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 32
                            radius: 16
                            color: Theme.surfaceContainer

                            TextInput {
                                id: wifiPwInput
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                verticalAlignment: TextInput.AlignVCenter
                                echoMode: TextInput.Password
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                clip: true
                                Keys.onReturnPressed: {
                                    Core.dispatch("network.connect", {
                                        apPath: qsRoot.pwTargetAp,
                                        ssid: qsRoot.pwTargetSsid,
                                        password: wifiPwInput.text
                                    });
                                    qsRoot.pwTargetSsid = "";
                                    wifiPwInput.text = "";
                                }

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: wifiPwInput.text.length === 0
                                    text: "Wi-Fi password"
                                    color: Theme.fgSurfaceVariant
                                    font.family: Theme.fontSans
                                    font.pixelSize: 12
                                }
                            }
                        }

                        Rectangle {
                            Layout.preferredHeight: 32
                            Layout.preferredWidth: joinTxt.implicitWidth + 20
                            radius: 16
                            color: Theme.primary

                            Text {
                                id: joinTxt
                                anchors.centerIn: parent
                                text: "Join"
                                color: Theme.fgPrimary
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    Core.dispatch("network.connect", {
                                        apPath: qsRoot.pwTargetAp,
                                        ssid: qsRoot.pwTargetSsid,
                                        password: wifiPwInput.text
                                    });
                                    qsRoot.pwTargetSsid = "";
                                    wifiPwInput.text = "";
                                }
                            }
                        }
                    }
                }
            }

            // Ethernet summary + interfaces list (PCI / USB tethering, connect / disconnect)
            ColumnLayout {
                visible: qsRoot.ethernetDevices.length > 0
                Layout.fillWidth: true
                spacing: 8

                // Connection header card (shown when no Wi-Fi adapter is present)
                Rectangle {
                    visible: !qsRoot.hasWifi
                    Layout.fillWidth: true
                    Layout.preferredHeight: 62
                    radius: 18
                    color: Theme.surfaceContainerHigh

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 14
                        spacing: 12

                        Rectangle {
                            Layout.preferredWidth: 38
                            Layout.preferredHeight: 38
                            radius: 19
                            color: qsRoot.ethConnected ? Theme.primaryContainer : Theme.surfaceContainerHighest

                            VectorIcon {
                                anchors.centerIn: parent
                                name: "ethernet"
                                iconSize: 18
                                color: qsRoot.ethConnected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            }
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                text: (qsRoot.primaryEthernet && qsRoot.primaryEthernet.connection)
                                    ? qsRoot.primaryEthernet.connection
                                    : (qsRoot.ethConnected ? "Wired connection" : "Ethernet")
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: (qsRoot.primaryEthernet && qsRoot.primaryEthernet.device)
                                    ? (qsRoot.primaryEthernet.device + " · Wired")
                                    : "No interface detected"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                            }
                        }

                        Rectangle {
                            height: 22
                            width: ethStatusTxt.implicitWidth + 14
                            radius: 11
                            color: qsRoot.ethConnected ? Theme.alpha(Theme.primary, 0.2) : Theme.surfaceContainerHighest
                            Text {
                                id: ethStatusTxt
                                anchors.centerIn: parent
                                text: qsRoot.ethConnected ? "Online" : "Offline"
                                color: qsRoot.ethConnected ? Theme.primary : Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }
                    }
                }

                // 2-column M3 metric tiles (IPv4 + Link Speed)
                GridLayout {
                    visible: !qsRoot.hasWifi
                    Layout.fillWidth: true
                    columns: 2
                    rowSpacing: 8
                    columnSpacing: 8

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 58
                        radius: 16
                        color: Theme.surfaceContainerHigh

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 11
                            spacing: 2
                            Text {
                                text: "IPv4 Address"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            Text {
                                text: (qsRoot.primaryEthernet && qsRoot.primaryEthernet.ip) ? qsRoot.primaryEthernet.ip : "—"
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 58
                        radius: 16
                        color: Theme.surfaceContainerHigh

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 11
                            spacing: 2
                            Text {
                                text: "Link Speed"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.Medium
                            }
                            Text {
                                text: (qsRoot.primaryEthernet && qsRoot.primaryEthernet.speed) ? qsRoot.primaryEthernet.speed : "—"
                                color: Theme.fgSurface
                                font.family: Theme.fontMono
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                    }
                }

                Text {
                    text: "ETHERNET INTERFACES"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                    font.letterSpacing: 0.6
                    Layout.leftMargin: 4
                    Layout.topMargin: 2
                }

                Repeater {
                    model: qsRoot.ethernetDevices
                    delegate: Rectangle {
                        id: ethDevCard
                        required property var modelData
                        readonly property bool isConnected: Boolean(modelData.connected)

                        Layout.fillWidth: true
                        implicitHeight: ethDevRow.implicitHeight + 18
                        radius: isConnected ? 18 : 14
                        color: ethDevMouse.containsMouse
                            ? (isConnected ? Theme.alpha(Theme.primaryContainer, 0.85) : Theme.surfaceContainerHighest)
                            : (isConnected ? Theme.primaryContainer : Theme.surfaceContainerHigh)
                        scale: ethDevMouse.pressed ? 0.97 : 1.0
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                        RowLayout {
                            id: ethDevRow
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 10

                            VectorIcon {
                                name: "ethernet"
                                iconSize: 16
                                color: ethDevCard.isConnected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2
                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 6
                                    Text {
                                        text: ethDevCard.modelData.connection || ethDevCard.modelData.device
                                        color: ethDevCard.isConnected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 12
                                        font.weight: Font.DemiBold
                                        elide: Text.ElideRight
                                        Layout.maximumWidth: 165
                                    }
                                    Rectangle {
                                        height: 16
                                        width: ethBusTxt.implicitWidth + 10
                                        radius: 8
                                        color: ethDevCard.isConnected ? Theme.alpha(Theme.fgPrimaryContainer, 0.14) : Theme.surfaceContainerHighest
                                        Text {
                                            id: ethBusTxt
                                            anchors.centerIn: parent
                                            text: ethDevCard.modelData.bus || "PCI"
                                            color: ethDevCard.isConnected ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                            font.family: Theme.fontMono
                                            font.pixelSize: 9
                                            font.weight: Font.DemiBold
                                        }
                                    }
                                    Item { Layout.fillWidth: true }
                                }
                                Text {
                                    text: ethDevCard.modelData.device + " · " + (ethDevCard.modelData.state || "")
                                    color: ethDevCard.isConnected ? Theme.alpha(Theme.fgPrimaryContainer, 0.8) : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                    Layout.fillWidth: true
                                }
                                Text {
                                    visible: Boolean(ethDevCard.modelData.ip || ethDevCard.modelData.speed)
                                    text: (ethDevCard.modelData.ip ? ethDevCard.modelData.ip : "")
                                        + (ethDevCard.modelData.ip && ethDevCard.modelData.speed ? " · " : "")
                                        + (ethDevCard.modelData.speed ? ethDevCard.modelData.speed : "")
                                    color: ethDevCard.isConnected ? Theme.alpha(Theme.fgPrimaryContainer, 0.85) : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                    Layout.fillWidth: true
                                }
                            }

                            Rectangle {
                                height: 24
                                width: ethBtnTxt.implicitWidth + 16
                                radius: 12
                                color: ethDevCard.isConnected ? Theme.alpha(Theme.fgPrimaryContainer, 0.16) : Theme.surfaceContainerHighest
                                Text {
                                    id: ethBtnTxt
                                    anchors.centerIn: parent
                                    text: ethDevCard.isConnected ? "Disconnect" : "Connect"
                                    color: ethDevCard.isConnected ? Theme.fgPrimaryContainer : Theme.primary
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                }
                            }
                        }

                        MouseArea {
                            id: ethDevMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: Core.dispatch("network.toggleEthernet", {
                                device: ethDevCard.modelData.device,
                                connected: ethDevCard.isConnected
                            })
                        }
                    }
                }
            }

            Rectangle {
                visible: (!qsRoot.hasWifi && qsRoot.ethernetDevices.length === 0) || (qsRoot.hasWifi && (!qsRoot.wifiEnabled || wifiModel.count === 0))
                Layout.fillWidth: true
                Layout.preferredHeight: 68
                radius: Theme.radiusLarge
                color: Theme.surfaceContainerHigh

                Text {
                    anchors.centerIn: parent
                    text: !qsRoot.hasWifi
                        ? "No network adapter detected"
                        : (!qsRoot.wifiEnabled
                            ? "Wi-Fi is turned off"
                            : (qsRoot.wifiScanning ? "Scanning for networks..." : "No networks found"))
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }
            }

            ListView {
                id: wifiListView
                Layout.fillWidth: true
                Layout.preferredHeight: contentHeight
                visible: qsRoot.hasWifi && qsRoot.wifiEnabled && wifiModel.count > 0
                interactive: false
                clip: true
                spacing: 6
                model: wifiModel

                add: Transition {
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: Motion.medium; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; from: 0.92; to: 1.0; duration: Motion.medium; easing.type: Easing.OutBack }
                    }
                }
                displaced: Transition {
                    SpringAnimation { properties: "x,y"; spring: 10.0; damping: 0.72; epsilon: 0.4 }
                }

                delegate: Rectangle {
                    id: netTile
                    required property string ssid
                    required property string apPath
                    required property bool active
                    required property bool known
                    required property int strength
                    required property bool secured
                    readonly property bool isConnecting: qsRoot.wifiConnectingSsid === ssid && !active

                    width: wifiListView.width
                    height: 46
                    radius: active ? 18 : 14
                    color: active
                        ? Theme.primaryContainer
                        : (isConnecting
                            ? Theme.alpha(Theme.primaryContainer, 0.32)
                            : (netM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh))
                    scale: netM.pressed ? 0.97 : 1.0

                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        spacing: 10

                        VectorIcon {
                            name: "wifi"
                            iconSize: 16
                            color: netTile.active ? Theme.fgPrimaryContainer : (netTile.isConnecting ? Theme.primary : Theme.fgSurface)
                            stateEnabled: true
                            stateConnected: true
                            stateStrength: netTile.strength
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0
                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: netTile.ssid
                                color: netTile.active ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: (netTile.active || netTile.isConnecting) ? Font.DemiBold : Font.Medium
                            }
                            Text {
                                visible: netTile.active || netTile.isConnecting
                                text: netTile.isConnecting ? "Connecting..." : "Connected · click to disconnect"
                                color: netTile.active
                                    ? Theme.alpha(Theme.fgPrimaryContainer, 0.78)
                                    : Theme.primary
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                            }
                        }

                        VectorIcon {
                            visible: netTile.secured && !netTile.active && !netTile.known
                            name: "lock"
                            iconSize: 13
                            color: Theme.fgSurfaceVariant
                        }

                        Text {
                            text: netTile.strength + "%"
                            color: netTile.active ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }
                    }

                    MouseArea {
                        id: netM
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: mouse => {
                            Core.playSound("tileClick", 0);
                            if (netTile.active) {
                                Core.dispatch("network.disconnect", {});
                            } else if (mouse.button === Qt.RightButton && netTile.secured) {
                                qsRoot.hotspotBarOpen = false;
                                qsRoot.pwTargetSsid = netTile.ssid;
                                qsRoot.pwTargetAp = netTile.apPath;
                                wifiPwInput.text = "";
                                wifiPwInput.forceActiveFocus();
                            } else if (netTile.secured && !netTile.known) {
                                qsRoot.hotspotBarOpen = false;
                                qsRoot.pwTargetSsid = netTile.ssid;
                                qsRoot.pwTargetAp = netTile.apPath;
                                wifiPwInput.text = "";
                                wifiPwInput.forceActiveFocus();
                            } else {
                                Core.dispatch("network.connect", { apPath: netTile.apPath, ssid: netTile.ssid });
                            }
                        }
                    }
                }
            }
        }

        // ── Bluetooth Subpage ──
        ColumnLayout {
            visible: qsRoot.activePage === "bluetooth"
            Layout.fillWidth: true
            spacing: 6

            Rectangle {
                visible: !qsRoot.btAvailable || !qsRoot.btPowered || btModel.count === 0
                Layout.fillWidth: true
                Layout.preferredHeight: 68
                radius: Theme.radiusLarge
                color: Theme.surfaceContainerHigh

                Text {
                    anchors.centerIn: parent
                    text: !qsRoot.btAvailable
                        ? "No Bluetooth adapter detected"
                        : (!qsRoot.btPowered
                            ? "Bluetooth is turned off"
                            : (qsRoot.btDiscovering ? "Scanning for devices..." : "No paired devices — press scan"))
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                }
            }

            ListView {
                id: btListView
                Layout.fillWidth: true
                Layout.preferredHeight: contentHeight
                visible: qsRoot.btAvailable && qsRoot.btPowered && btModel.count > 0
                interactive: false
                clip: true
                spacing: 6
                model: btModel

                add: Transition {
                    ParallelAnimation {
                        NumberAnimation { property: "opacity"; from: 0.0; to: 1.0; duration: Motion.medium; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; from: 0.92; to: 1.0; duration: Motion.medium; easing.type: Easing.OutBack }
                    }
                }
                displaced: Transition {
                    SpringAnimation { properties: "x,y"; spring: 10.0; damping: 0.72; epsilon: 0.4 }
                }

                delegate: Rectangle {
                    id: btTile
                    required property string path
                    required property string name
                    required property bool connected
                    required property bool paired

                    width: btListView.width
                    height: 46
                    radius: connected ? 18 : 14
                    color: connected
                        ? Theme.primaryContainer
                        : (bm.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    scale: bm.pressed ? 0.97 : 1.0

                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Behavior on radius { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        spacing: 10

                        VectorIcon {
                            name: "bluetooth"
                            iconSize: 16
                            color: btTile.connected ? Theme.fgPrimaryContainer : Theme.fgSurface
                            accentColor: btTile.connected ? Theme.fgPrimaryContainer : Theme.primary
                            statePowered: true
                            stateConnected: btTile.connected
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0
                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: btTile.name
                                color: btTile.connected ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: btTile.connected ? Font.DemiBold : Font.Medium
                            }
                            Text {
                                text: btTile.connected ? "Connected" : (btTile.paired ? "Paired" : "Available")
                                color: btTile.connected ? Theme.alpha(Theme.fgPrimaryContainer, 0.78) : Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                            }
                        }
                    }

                    MouseArea {
                        id: bm
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("tileClick", 0);
                            if (btTile.connected) Core.dispatch("bluetooth.disconnect", { path: btTile.path });
                            else Core.dispatch("bluetooth.connect", { path: btTile.path });
                        }
                    }
                }
            }
        }

        // ── Audio / Sound Subpage ──
        Flickable {
            id: audioSubFlick
            visible: qsRoot.activePage === "audio"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(520, audioSubCol.implicitHeight)
            contentWidth: width
            contentHeight: audioSubCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            ColumnLayout {
                id: audioSubCol
                width: audioSubFlick.width
                spacing: 12

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        text: "Output volume"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                    Item { Layout.fillWidth: true }
                    Text {
                        text: qsRoot.muted ? "Muted" : (Math.round(qsRoot.volume * 100) + "%")
                        color: qsRoot.muted ? Theme.error : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    A17Slider {
                        iconName: "volume"
                        value: qsRoot.volume
                        muted: qsRoot.muted
                        onValueEdited: v => Core.dispatch("audio.setVolume", { value: v })
                    }

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 34
                        radius: 17
                        color: qsRoot.muted
                            ? Theme.error
                            : (outMuteM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        scale: outMuteM.pressed ? 0.90 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        VectorIcon {
                            anchors.centerIn: parent
                            name: "volume"
                            iconSize: 16
                            color: qsRoot.muted ? Theme.fgError : Theme.fgSurface
                            errorColor: color
                            stateVolume: qsRoot.volume
                            stateMuted: qsRoot.muted
                        }

                        MouseArea {
                            id: outMuteM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Core.dispatch("audio.toggleMute", {})
                        }
                    }
                }
            }

            // Output Sinks Selector
            ColumnLayout {
                readonly property var sinks: (Core.audio && Core.audio.sinks) ? Core.audio.sinks : []
                visible: sinks.length > 0
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: "Output device"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                Repeater {
                    model: parent.sinks

                    delegate: Rectangle {
                        id: sinkTile
                        required property var modelData
                        readonly property bool isDef: Boolean(modelData.isDefault)
                        Layout.fillWidth: true
                        Layout.preferredHeight: 40
                        radius: isDef ? 16 : 12
                        color: isDef
                            ? Theme.primaryContainer
                            : (sinkM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 8

                            VectorIcon {
                                name: sinkTile.isDef ? "check" : "volume"
                                iconSize: 14
                                color: sinkTile.isDef ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                stateVolume: 0.7
                                stateMuted: false
                            }

                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: sinkTile.modelData.description || sinkTile.modelData.name || "Output"
                                color: sinkTile.isDef ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: sinkTile.isDef ? Font.DemiBold : Font.Medium
                            }
                        }

                        MouseArea {
                            id: sinkM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("tileClick", 0);
                                Core.dispatch("audio.setDefaultSink", { name: sinkTile.modelData.name });
                            }
                        }
                    }
                }
            }

            // Input Volume (Microphone)
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        text: "Input volume"
                        color: Theme.fgSurfaceVariant
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.Medium
                    }
                    Item { Layout.fillWidth: true }
                    Text {
                        text: qsRoot.micMuted ? "Muted" : (Math.round(qsRoot.micVolume * 100) + "%")
                        color: qsRoot.micMuted ? Theme.error : Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    A17Slider {
                        iconName: "mic"
                        value: qsRoot.micVolume
                        muted: qsRoot.micMuted
                        onValueEdited: v => Core.dispatch("audio.setMicVolume", { value: v })
                    }

                    Rectangle {
                        Layout.preferredWidth: 34
                        Layout.preferredHeight: 34
                        radius: 17
                        color: qsRoot.micMuted
                            ? Theme.error
                            : (micMuteM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        scale: micMuteM.pressed ? 0.90 : 1.0
                        Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        VectorIcon {
                            anchors.centerIn: parent
                            name: "mic"
                            iconSize: 16
                            color: qsRoot.micMuted ? Theme.fgError : Theme.fgSurface
                            errorColor: color
                            stateMuted: qsRoot.micMuted
                        }

                        MouseArea {
                            id: micMuteM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("toggleSwitch", qsRoot.micMuted ? 1.0 : 0.0);
                                Core.dispatch("audio.toggleMicMute", {});
                            }
                        }
                    }
                }
            }

            // Input Sources Selector
            ColumnLayout {
                readonly property var sources: (Core.audio && Core.audio.sources) ? Core.audio.sources : []
                visible: sources.length > 0
                Layout.fillWidth: true
                spacing: 6

                Text {
                    text: "Input device"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                Repeater {
                    model: parent.sources

                    delegate: Rectangle {
                        id: srcTile
                        required property var modelData
                        readonly property bool isDef: Boolean(modelData.isDefault)
                        Layout.fillWidth: true
                        Layout.preferredHeight: 40
                        radius: isDef ? 16 : 12
                        color: isDef
                            ? Theme.primaryContainer
                            : (srcM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                        Behavior on color { ColorAnimation { duration: Motion.fast } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 8

                            VectorIcon {
                                name: srcTile.isDef ? "check" : "mic"
                                iconSize: 14
                                color: srcTile.isDef ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                stateMuted: false
                            }

                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: srcTile.modelData.description || srcTile.modelData.name || "Input"
                                color: srcTile.isDef ? Theme.fgPrimaryContainer : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: srcTile.isDef ? Font.DemiBold : Font.Medium
                            }
                        }

                        MouseArea {
                            id: srcM
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onEntered: Core.playSound("hover", 0)
                            onClicked: {
                                Core.playSound("tileClick", 0);
                                Core.dispatch("audio.setDefaultSource", { name: srcTile.modelData.name });
                            }
                        }
                    }
                }
            }

            // Per-App Audio Streams
            ColumnLayout {
                visible: audioAppsModel.count > 0
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: "Apps"
                    color: Theme.fgSurfaceVariant
                    font.family: Theme.fontSans
                    font.pixelSize: 11
                    font.weight: Font.DemiBold
                }

                Repeater {
                    model: audioAppsModel

                    delegate: ColumnLayout {
                        id: appRow
                        required property int streamIndex
                        required property string name
                        required property bool muted
                        required property real volume

                        Layout.fillWidth: true
                        spacing: 4

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: appRow.name
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.Medium
                            }
                            Text {
                                text: appRow.muted ? "Muted" : (Math.round(appRow.volume * 100) + "%")
                                color: appRow.muted ? Theme.error : Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8

                            A17Slider {
                                iconName: "volume"
                                value: Math.min(1.0, appRow.volume)
                                muted: appRow.muted
                                onValueEdited: v => Core.dispatch("audio.setAppVolume", { index: appRow.streamIndex, value: v })
                            }

                            Rectangle {
                                Layout.preferredWidth: 34
                                Layout.preferredHeight: 34
                                radius: 17
                                color: appRow.muted
                                    ? Theme.error
                                    : (appMuteM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                                scale: appMuteM.pressed ? 0.90 : 1.0
                                Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                Behavior on color { ColorAnimation { duration: Motion.fast } }

                                VectorIcon {
                                    anchors.centerIn: parent
                                    name: "volume"
                                    iconSize: 15
                                    color: appRow.muted ? Theme.fgError : Theme.fgSurface
                                    errorColor: color
                                    stateVolume: appRow.volume
                                    stateMuted: appRow.muted
                                }

                                MouseArea {
                                    id: appMuteM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: Core.dispatch("audio.toggleAppMute", { index: appRow.streamIndex })
                                }
                            }
                        }
                    }
                }
            }

            // Hardware Profiles (PipeWire-Pulse cards — collapsed by default)
            ColumnLayout {
                id: cardProfilesSection
                readonly property var cards: (Core.audio && Core.audio.cards) ? Core.audio.cards : []
                visible: cards.length > 0
                Layout.fillWidth: true
                spacing: 6

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 36
                    radius: 14
                    color: qsRoot.audioProfilesExpanded
                        ? Theme.surfaceContainerHigh
                        : (cardHdrM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                    Behavior on color { ColorAnimation { duration: Motion.fast } }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 8

                        VectorIcon {
                            name: "chevronRight"
                            iconSize: 11
                            color: qsRoot.audioProfilesExpanded ? Theme.primary : Theme.fgSurfaceVariant
                            rotation: qsRoot.audioProfilesExpanded ? 90 : 0
                            Behavior on rotation { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: "Hardware Profiles"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }

                        Rectangle {
                            height: 18
                            width: cardCountTxt.implicitWidth + 12
                            radius: 9
                            color: Theme.surfaceContainer
                            Text {
                                id: cardCountTxt
                                anchors.centerIn: parent
                                text: String(cardProfilesSection.cards.length)
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                        }
                    }

                    MouseArea {
                        id: cardHdrM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            qsRoot.audioProfilesExpanded = !qsRoot.audioProfilesExpanded;
                            Core.playSound("tileClick", 0);
                        }
                    }
                }

                ColumnLayout {
                    visible: qsRoot.audioProfilesExpanded
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: cardProfilesSection.cards

                        delegate: Rectangle {
                            id: cardBox
                            required property var modelData
                            readonly property string cardName: String(modelData.name || "")
                            readonly property string cardDesc: String(modelData.description || cardName)
                            readonly property string activeProf: String(modelData.activeProfile || "")
                            readonly property var profList: modelData.profiles || []
                            readonly property string activeProfDesc: {
                                for (let i = 0; i < profList.length; i++) {
                                    if (String(profList[i].name) === activeProf) {
                                        return String(profList[i].description || activeProf);
                                    }
                                }
                                return activeProf || "None";
                            }
                            readonly property bool expanded: qsRoot.expandedAudioCard === cardName

                            Layout.fillWidth: true
                            implicitHeight: cardInnerCol.implicitHeight + 16
                            radius: 14
                            color: Theme.surfaceContainerHigh
                            border.width: expanded ? 1 : 0
                            border.color: Theme.alpha(Theme.primary, 0.32)
                            clip: true

                            ColumnLayout {
                                id: cardInnerCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: 8
                                spacing: 6

                                Item {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 34

                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 4
                                        anchors.rightMargin: 4
                                        spacing: 8

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 1
                                            Text {
                                                Layout.fillWidth: true
                                                elide: Text.ElideRight
                                                text: cardBox.cardDesc
                                                color: Theme.fgSurface
                                                font.family: Theme.fontSans
                                                font.pixelSize: 11
                                                font.weight: Font.DemiBold
                                            }
                                            Text {
                                                Layout.fillWidth: true
                                                elide: Text.ElideRight
                                                text: cardBox.activeProfDesc
                                                color: Theme.primary
                                                font.family: Theme.fontSans
                                                font.pixelSize: 10
                                                font.weight: Font.Medium
                                            }
                                        }

                                        VectorIcon {
                                            name: "chevronRight"
                                            iconSize: 11
                                            color: cardBox.expanded ? Theme.primary : Theme.fgSurfaceVariant
                                            rotation: cardBox.expanded ? 90 : 0
                                            Behavior on rotation { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                                        }
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onEntered: Core.playSound("hover", 0)
                                        onClicked: {
                                            qsRoot.expandedAudioCard = cardBox.expanded ? "" : cardBox.cardName;
                                            Core.playSound("tileClick", 0);
                                        }
                                    }
                                }

                                ColumnLayout {
                                    visible: cardBox.expanded
                                    Layout.fillWidth: true
                                    spacing: 4

                                    Repeater {
                                        model: cardBox.profList

                                        delegate: Rectangle {
                                            id: profRow
                                            required property var modelData
                                            readonly property string pName: String(modelData.name || "")
                                            readonly property string pDesc: String(modelData.description || pName)
                                            readonly property bool avail: Boolean(modelData.available)
                                            readonly property bool isCur: pName === cardBox.activeProf
                                            readonly property int nSinks: Number(modelData.sinks || 0)
                                            readonly property int nSources: Number(modelData.sources || 0)

                                            Layout.fillWidth: true
                                            implicitHeight: profRowLayout.implicitHeight + 12
                                            radius: isCur ? 12 : 10
                                            opacity: avail ? 1.0 : 0.42
                                            color: isCur
                                                ? Theme.primaryContainer
                                                : ((avail && profRowM.containsMouse) ? Theme.surfaceContainerHighest : Theme.surfaceContainer)
                                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                                            RowLayout {
                                                id: profRowLayout
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.verticalCenter: parent.verticalCenter
                                                anchors.leftMargin: 10
                                                anchors.rightMargin: 10
                                                spacing: 8

                                                VectorIcon {
                                                    visible: profRow.isCur
                                                    name: "check"
                                                    iconSize: 13
                                                    color: Theme.fgPrimaryContainer
                                                }

                                                ColumnLayout {
                                                    Layout.fillWidth: true
                                                    spacing: 0
                                                    Text {
                                                        Layout.fillWidth: true
                                                        elide: Text.ElideRight
                                                        text: profRow.pDesc
                                                        color: profRow.isCur ? Theme.fgPrimaryContainer : Theme.fgSurface
                                                        font.family: Theme.fontSans
                                                        font.pixelSize: 11
                                                        font.weight: profRow.isCur ? Font.DemiBold : Font.Medium
                                                    }
                                                    Text {
                                                        visible: !profRow.avail || (profRow.nSinks > 0 || profRow.nSources > 0)
                                                        Layout.fillWidth: true
                                                        elide: Text.ElideRight
                                                        text: !profRow.avail
                                                            ? "Unavailable"
                                                            : ((profRow.nSinks > 0 ? (profRow.nSinks + " out") : "")
                                                                + (profRow.nSinks > 0 && profRow.nSources > 0 ? " · " : "")
                                                                + (profRow.nSources > 0 ? (profRow.nSources + " in") : ""))
                                                        color: profRow.isCur
                                                            ? Theme.alpha(Theme.fgPrimaryContainer, 0.78)
                                                            : Theme.fgSurfaceVariant
                                                        font.family: Theme.fontSans
                                                        font.pixelSize: 9
                                                    }
                                                }
                                            }

                                            MouseArea {
                                                id: profRowM
                                                anchors.fill: parent
                                                enabled: profRow.avail && !profRow.isCur
                                                hoverEnabled: profRow.avail
                                                cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                                onEntered: if (profRow.avail) Core.playSound("hover", 0)
                                                onClicked: {
                                                    Core.playSound("tileClick", 0);
                                                    Core.dispatch("audio.setCardProfile", {
                                                        card: cardBox.cardName,
                                                        profile: profRow.pName
                                                    });
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            }
        }

        // ── Night Light Subpage (ported from v1) ──
        ColumnLayout {
            visible: qsRoot.activePage === "nightlight"
            Layout.fillWidth: true
            spacing: 8

            // Master toggle + live Kelvin readout
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 46
                radius: 16
                color: Theme.surfaceContainerHigh

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 12
                    spacing: 8

                    Text {
                        text: "󰖔"
                        color: qsRoot.nightLightOn ? "#F59E0B" : Theme.fgSurfaceVariant
                        font.family: Theme.fontMono
                        font.pixelSize: 16
                    }
                    Text {
                        Layout.fillWidth: true
                        text: qsRoot.nightLightOn ? ("Active · " + qsRoot.nightLightTemp + "K") : "Off"
                        color: Theme.fgSurface
                        font.family: Theme.fontSans
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }
                    Rectangle {
                        Layout.preferredWidth: 44
                        Layout.preferredHeight: 24
                        radius: 12
                        color: qsRoot.nightLightOn ? Theme.primary : Theme.surfaceContainerHighest
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            x: qsRoot.nightLightOn ? (parent.width - width - 3) : 3
                            width: 18; height: 18; radius: 9
                            color: qsRoot.nightLightOn ? Theme.fgPrimary : Theme.fgSurfaceVariant
                            Behavior on x { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Core.dispatch("nightlight.setEnabled", { enabled: !qsRoot.nightLightOn })
                        }
                    }
                }
            }

            // Live Kelvin & intensity status bar
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 54
                radius: 16
                color: Theme.surfaceContainerHigh

                readonly property real ratio: qsRoot.nightLightOn
                    ? Math.max(0.0, Math.min(1.0, qsRoot.nightLightIntensity / 100.0))
                    : 0.0

                ColumnLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    anchors.topMargin: 9
                    anchors.bottomMargin: 9
                    spacing: 6

                    RowLayout {
                        Layout.fillWidth: true
                        Text { text: "6500K"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10 }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: qsRoot.nightLightOn
                                ? (qsRoot.nightLightTemp + "K · " + Math.round(qsRoot.nightLightIntensity) + "%")
                                : "6500K · 0%"
                            color: qsRoot.nightLightOn ? "#F59E0B" : Theme.fgSurfaceVariant
                            font.family: Theme.fontMono
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }
                        Item { Layout.fillWidth: true }
                        Text { text: "2200K"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 10 }
                    }

                    Rectangle {
                        id: qsNlTrack
                        Layout.fillWidth: true
                        Layout.preferredHeight: 8
                        radius: 4
                        color: Theme.surfaceContainerHighest
                        clip: true

                        Rectangle {
                            id: qsNlFill
                            anchors.left: parent.left
                            anchors.top: parent.top
                            anchors.bottom: parent.bottom
                            width: Math.max(parent.parent.parent.ratio > 0.01 ? 8 : 0, qsNlTrack.width * parent.parent.parent.ratio)
                            radius: 4
                            clip: true
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0.0; color: "#FBBF24" }
                                GradientStop { position: 1.0; color: "#EA580C" }
                            }
                            Behavior on width { SpringAnimation { spring: Motion.morphSpring; damping: Motion.morphDamping } }

                            Rectangle {
                                id: qsNlShimmer
                                visible: qsRoot.nightLightOn && qsRoot.nightLightDirection !== 0 && qsNlFill.width > 16
                                width: 36
                                anchors.top: parent.top
                                anchors.bottom: parent.bottom
                                opacity: 0.48
                                property real progress: 0.0
                                x: qsRoot.nightLightDirection > 0
                                    ? (-width + progress * (qsNlFill.width + width))
                                    : (qsNlFill.width - progress * (qsNlFill.width + width))
                                gradient: Gradient {
                                    orientation: Gradient.Horizontal
                                    GradientStop { position: 0.0; color: "transparent" }
                                    GradientStop { position: 0.5; color: "#FFFFFF" }
                                    GradientStop { position: 1.0; color: "transparent" }
                                }

                                NumberAnimation on progress {
                                    running: qsNlShimmer.visible && qsRoot.activePage === "nightlight"
                                    loops: Animation.Infinite
                                    from: 0.0
                                    to: 1.0
                                    duration: 1100
                                    easing.type: Easing.InOutSine
                                }
                            }
                        }
                    }
                }
            }

            // Editable schedule stops
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4

                Repeater {
                    model: qsRoot.nightLightSchedule

                    delegate: Rectangle {
                        id: qsNlStopRow
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        Layout.preferredHeight: 38
                        radius: 12
                        color: Theme.surfaceContainerHigh

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 6

                            Rectangle {
                                Layout.preferredWidth: 58
                                Layout.preferredHeight: 26
                                radius: 8
                                color: qsNlTimeEdit.activeFocus ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                                border.width: qsNlTimeEdit.activeFocus ? 1 : 0
                                border.color: Theme.primary

                                TextInput {
                                    id: qsNlTimeEdit
                                    anchors.fill: parent
                                    horizontalAlignment: TextInput.AlignHCenter
                                    verticalAlignment: TextInput.AlignVCenter
                                    text: String(qsNlStopRow.modelData.time || "20:00")
                                    color: Theme.fgSurface
                                    font.family: Theme.fontMono
                                    font.pixelSize: 11
                                    font.weight: Font.Medium
                                    maximumLength: 5
                                    selectByMouse: true
                                    onEditingFinished: Core.dispatch("nightlight.updateStop", {
                                        index: qsNlStopRow.index,
                                        time: text,
                                        intensity: Number(qsNlStopRow.modelData.intensity || 0)
                                    })
                                    Keys.onReturnPressed: { focus = false; editingFinished(); }
                                }
                            }

                            Item { Layout.fillWidth: true }

                            Rectangle {
                                Layout.preferredWidth: 24; Layout.preferredHeight: 24; radius: 8
                                color: qsNlMinusM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                                Text { anchors.centerIn: parent; text: "−"; color: Theme.fgSurface; font.pixelSize: 12; font.weight: Font.Bold }
                                MouseArea {
                                    id: qsNlMinusM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                    onClicked: Core.dispatch("nightlight.setStopIntensity", {
                                        index: qsNlStopRow.index,
                                        intensity: Math.max(0, Number(qsNlStopRow.modelData.intensity || 0) - 10)
                                    })
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 50
                                Layout.preferredHeight: 26
                                radius: 8
                                color: qsNlPctEdit.activeFocus ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                                border.width: qsNlPctEdit.activeFocus ? 1 : 0
                                border.color: Theme.primary

                                Row {
                                    anchors.centerIn: parent
                                    spacing: 1
                                    TextInput {
                                        id: qsNlPctEdit
                                        width: 26
                                        horizontalAlignment: TextInput.AlignRight
                                        text: String(qsNlStopRow.modelData.intensity !== undefined ? qsNlStopRow.modelData.intensity : 0)
                                        color: "#F59E0B"
                                        font.family: Theme.fontMono
                                        font.pixelSize: 11
                                        font.weight: Font.DemiBold
                                        maximumLength: 3
                                        selectByMouse: true
                                        validator: IntValidator { bottom: 0; top: 100 }
                                        onEditingFinished: Core.dispatch("nightlight.updateStop", {
                                            index: qsNlStopRow.index,
                                            time: String(qsNlStopRow.modelData.time || "20:00"),
                                            intensity: parseInt(text, 10) || 0
                                        })
                                        Keys.onReturnPressed: { focus = false; editingFinished(); }
                                    }
                                    Text { text: "%"; color: Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 11 }
                                }
                            }

                            Rectangle {
                                Layout.preferredWidth: 24; Layout.preferredHeight: 24; radius: 8
                                color: qsNlPlusM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer
                                Text { anchors.centerIn: parent; text: "+"; color: Theme.fgSurface; font.pixelSize: 12; font.weight: Font.Bold }
                                MouseArea {
                                    id: qsNlPlusM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                    onClicked: Core.dispatch("nightlight.setStopIntensity", {
                                        index: qsNlStopRow.index,
                                        intensity: Math.min(100, Number(qsNlStopRow.modelData.intensity || 0) + 10)
                                    })
                                }
                            }

                            Rectangle {
                                visible: qsRoot.nightLightSchedule.length > 1
                                Layout.preferredWidth: 24; Layout.preferredHeight: 24; radius: 8
                                color: qsNlDelM.containsMouse ? Theme.alpha("#EF4444", 0.25) : "transparent"
                                Text { anchors.centerIn: parent; text: "󰅖"; color: qsNlDelM.containsMouse ? "#EF4444" : Theme.fgSurfaceVariant; font.family: Theme.fontMono; font.pixelSize: 11 }
                                MouseArea {
                                    id: qsNlDelM; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                    onClicked: Core.dispatch("nightlight.removeStop", { index: qsNlStopRow.index })
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 34
                Layout.topMargin: 4
                radius: 12
                color: qsNlAddM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
                Behavior on color { ColorAnimation { duration: Motion.fast } }

                Text {
                    anchors.centerIn: parent
                    text: "+ Add schedule"
                    color: qsNlAddM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                    font.family: Theme.fontSans
                    font.pixelSize: 12
                    font.weight: Font.Medium
                }

                MouseArea {
                    id: qsNlAddM
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Core.dispatch("nightlight.addStop", { time: "21:00", intensity: 50 })
                }
            }
        }

        // ── Shell Sounds Subpage ──
        Flickable {
            id: soundsSubFlick
            visible: qsRoot.activePage === "sounds"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(500, soundsSubCol.implicitHeight)
            contentWidth: width
            contentHeight: soundsSubCol.implicitHeight
            interactive: !qsRoot._soundSliderDragging
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            ColumnLayout {
                id: soundsSubCol
                width: soundsSubFlick.width
                spacing: 10

                // Auto-mute status badge (only when currently paused by fullscreen / DND)
                Rectangle {
                    visible: qsRoot.soundsOn && (qsRoot.soundsMutedByFs || qsRoot.soundsMutedByDnd)
                    Layout.fillWidth: true
                    implicitHeight: 30
                    radius: 15
                    color: Theme.alpha(Theme.tertiary, 0.16)
                    border.width: 1
                    border.color: Theme.alpha(Theme.tertiary, 0.35)

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 6
                        VectorIcon { name: "bell"; iconSize: 13; color: Theme.tertiary; stateDnd: true }
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: qsRoot.soundsMutedByDnd
                                ? "Auto-muted · Do Not Disturb is active"
                                : "Auto-muted · Fullscreen window active"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                            font.weight: Font.Medium
                        }
                    }
                }

                // Discrete evdev input-group permission hint (never blocks UI sounds)
                Rectangle {
                    visible: qsRoot.soundsEvdevDenied
                    Layout.fillWidth: true
                    implicitHeight: evdevBannerCol.implicitHeight + 20
                    radius: 18
                    color: Theme.alpha(Theme.primaryContainer, 0.42)
                    border.width: 1
                    border.color: Theme.alpha(Theme.primary, 0.35)

                    ColumnLayout {
                        id: evdevBannerCol
                        anchors.fill: parent
                        anchors.margins: 10
                        spacing: 6

                        Text {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: "Global mouse & keyboard sounds need access to /dev/input. Shell UI sounds still work."
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 10
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 26
                                radius: 10
                                color: Theme.surfaceContainer
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    elide: Text.ElideRight
                                    text: "sudo usermod -aG input $USER"
                                    color: Theme.primary
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                }
                            }

                            Rectangle {
                                Layout.preferredHeight: 26
                                Layout.preferredWidth: copyCmdTxt.implicitWidth + 16
                                radius: 13
                                color: qsRoot.soundsCmdCopied ? Theme.primary : Theme.surfaceContainerHighest
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Text {
                                    id: copyCmdTxt
                                    anchors.centerIn: parent
                                    text: qsRoot.soundsCmdCopied ? "Copied" : "Copy"
                                    color: qsRoot.soundsCmdCopied ? Theme.fgPrimary : Theme.fgSurface
                                    font.family: Theme.fontSans
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        Core.copyToClipboard("sudo usermod -aG input $USER");
                                        qsRoot.soundsCmdCopied = true;
                                        soundsCmdCopiedTimer.restart();
                                        Core.playSound("settingsButton", 0);
                                    }
                                }
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: "Log out and back in after adding your user to the input group."
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 9
                        }
                    }
                }

                // Volume + Profile Card
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: sndMainCardCol.implicitHeight + 24
                    radius: 20
                    color: Theme.surfaceContainerHigh

                    ColumnLayout {
                        id: sndMainCardCol
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 10

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                Layout.fillWidth: true
                                text: "Effect volume"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 12
                                font.weight: Font.Medium
                            }
                            Text {
                                text: qsRoot.soundsOn ? (Math.round(qsRoot.soundsVolume * 100) + "%") : "Off"
                                color: qsRoot.soundsOn ? Theme.primary : Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 11
                                font.weight: Font.Bold
                            }
                        }

                        A17Slider {
                            Layout.fillWidth: true
                            iconName: "sounds"
                            value: qsRoot.soundsVolume
                            muted: !qsRoot.soundsOn
                            onValueEdited: v => {
                                Core.dispatch("sound.setVolume", { volume: v });
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 1
                            color: Theme.alpha(Theme.outlineVariant, 0.3)
                        }

                        Text {
                            text: "Sound profile"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.Medium
                        }

                        Flow {
                            Layout.fillWidth: true
                            spacing: 6

                            Repeater {
                                model: qsRoot.soundsAllProfiles
                                delegate: Rectangle {
                                    id: profPill
                                    required property var modelData
                                    readonly property bool sel: qsRoot.soundsProfile === modelData.id
                                    height: 28
                                    width: profTxt.implicitWidth + 20
                                    radius: 14
                                    color: sel
                                        ? Theme.primary
                                        : (profM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainer)
                                    scale: profM.pressed ? 0.94 : 1.0
                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                    Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                                    Text {
                                        id: profTxt
                                        anchors.centerIn: parent
                                        text: profPill.modelData.custom ? ("★ " + profPill.modelData.label) : profPill.modelData.label
                                        color: profPill.sel ? Theme.fgPrimary : Theme.fgSurface
                                        font.family: Theme.fontSans
                                        font.pixelSize: 11
                                        font.weight: profPill.sel ? Font.DemiBold : Font.Medium
                                    }

                                    MouseArea {
                                        id: profM
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onEntered: Core.playSound("hover", 0)
                                        onClicked: {
                                            Core.dispatch("sound.setProfile", { profile: profPill.modelData.id });
                                            Core.playSound("tileClick", 0);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Individual Event Categories Card (expandable per-sound volume & pitch tuning)
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: sndCatCol.implicitHeight + 22
                    radius: 20
                    color: Theme.surfaceContainerHigh

                    ColumnLayout {
                        id: sndCatCol
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 6

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 6
                            Text {
                                Layout.fillWidth: true
                                text: "Sound events"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                            Rectangle {
                                visible: qsRoot.anySoundTuned
                                Layout.preferredHeight: 20
                                Layout.preferredWidth: rstAllTxt.implicitWidth + 14
                                radius: 10
                                color: rstAllM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainer
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Text {
                                    id: rstAllTxt
                                    anchors.centerIn: parent
                                    text: "Reset all"
                                    color: rstAllM.containsMouse ? Theme.fgPrimaryContainer : Theme.primary
                                    font.family: Theme.fontSans
                                    font.pixelSize: 9
                                    font.weight: Font.DemiBold
                                }
                                MouseArea {
                                    id: rstAllM
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        Core.dispatch("sound.resetEventTuning", {});
                                        Core.playSound("settingsButton", 0);
                                    }
                                }
                            }
                            Text {
                                visible: !qsRoot.soundsEvdevDenied && qsRoot.soundsEvdevCount > 0
                                text: qsRoot.soundsEvdevCount + " dev"
                                color: Theme.fgSurfaceVariant
                                font.family: Theme.fontMono
                                font.pixelSize: 9
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: "Tap any sound to tune individual volume & pitch"
                            color: Theme.alpha(Theme.fgSurfaceVariant, 0.8)
                            font.family: Theme.fontSans
                            font.pixelSize: 9
                        }

                        Repeater {
                            model: [
                                { key: "mouseClick",      label: "Mouse clicks",        tag: "Global", preview: "mouseClick",     pval: 1.0, lowHint: "Deep",   highHint: "Crisp" },
                                { key: "keyPress",        label: "Keyboard typing",     tag: "Global", preview: "keyPress",       pval: 0.0, lowHint: "Tuku",   highHint: "Tiki" },
                                { key: "mouseMove",       label: "Wood cursor glide",   tag: "Global", preview: "",               pval: 0.0, lowHint: "Walnut", highHint: "Maple" },
                                { key: "scrollWheel",     label: "Scroll wheel",        tag: "Global", preview: "scrollWheel",    pval: 1.0, lowHint: "Deep",   highHint: "Sharp" },
                                { key: "panels",          label: "Panels & overlays",   tag: "Shell",  preview: "panelExpand",    pval: 0.0, lowHint: "Deep",  highHint: "Airy" },
                                { key: "tiles",           label: "Tiles & icons",       tag: "Shell",  preview: "tileClick",      pval: 0.0, lowHint: "Warm",  highHint: "Bright" },
                                { key: "sliders",         label: "Sliders",             tag: "Shell",  preview: "sliderDrag",     pval: 0.6, lowHint: "Low",   highHint: "High" },
                                { key: "toggles",         label: "Toggles & switches",  tag: "Shell",  preview: "toggleSwitch",   pval: 1.0, lowHint: "Low",   highHint: "High" },
                                { key: "settingsButtons", label: "Settings buttons",    tag: "Shell",  preview: "settingsButton", pval: 0.0, lowHint: "Warm",  highHint: "Crisp" },
                                { key: "hover",           label: "Hover ticks",         tag: "Shell",  preview: "hover",          pval: 0.0, lowHint: "Soft",  highHint: "Crisp" }
                            ]

                            delegate: Rectangle {
                                id: evCard
                                required property var modelData
                                readonly property bool checked: qsRoot.soundEventOn(modelData.key)
                                readonly property bool globalBlocked: modelData.tag === "Global" && qsRoot.soundsEvdevDenied
                                readonly property bool expanded: qsRoot.expandedSoundKey === modelData.key
                                readonly property real evVol: qsRoot.soundEventVol(modelData.key)
                                readonly property real evPitch: qsRoot.soundEventPitch(modelData.key)
                                readonly property real evSt: qsRoot.pitchToSemitones(evPitch)
                                readonly property bool tuned: qsRoot.isSoundTuned(modelData.key)

                                Layout.fillWidth: true
                                implicitHeight: evInnerCol.implicitHeight + (expanded ? 14 : 6)
                                radius: expanded ? 14 : 10
                                color: expanded
                                    ? Theme.surfaceContainer
                                    : (evHeadM.containsMouse ? Theme.alpha(Theme.surfaceContainer, 0.72) : "transparent")
                                border.width: expanded ? 1 : 0
                                border.color: Theme.alpha(Theme.primary, 0.30)
                                opacity: globalBlocked ? 0.52 : 1.0
                                clip: true
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Behavior on radius { NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }

                                ColumnLayout {
                                    id: evInnerCol
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.top: parent.top
                                    anchors.leftMargin: 6
                                    anchors.rightMargin: 6
                                    anchors.topMargin: 3
                                    spacing: 6

                                    // Row header: chevron + label + tuned dot + tag + toggle
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 6

                                        Item {
                                            Layout.fillWidth: true
                                            Layout.preferredHeight: 26

                                            RowLayout {
                                                anchors.fill: parent
                                                spacing: 6

                                                VectorIcon {
                                                    name: "chevronRight"
                                                    iconSize: 10
                                                    color: evCard.expanded ? Theme.primary : Theme.fgSurfaceVariant
                                                    rotation: evCard.expanded ? 90 : 0
                                                    Behavior on rotation { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
                                                }

                                                Text {
                                                    Layout.fillWidth: true
                                                    elide: Text.ElideRight
                                                    text: evCard.modelData.label
                                                    color: Theme.fgSurface
                                                    font.family: Theme.fontSans
                                                    font.pixelSize: 11
                                                    font.weight: evCard.expanded ? Font.DemiBold : Font.Medium
                                                }

                                                Rectangle {
                                                    visible: evCard.tuned
                                                    width: 6
                                                    height: 6
                                                    radius: 3
                                                    color: Theme.primary
                                                }

                                                Rectangle {
                                                    height: 16
                                                    width: tagLbl.implicitWidth + 10
                                                    radius: 8
                                                    color: evCard.modelData.tag === "Global"
                                                        ? Theme.alpha(Theme.primary, 0.16)
                                                        : Theme.surfaceContainerHighest
                                                    Text {
                                                        id: tagLbl
                                                        anchors.centerIn: parent
                                                        text: evCard.modelData.tag
                                                        color: evCard.modelData.tag === "Global" ? Theme.primary : Theme.fgSurfaceVariant
                                                        font.family: Theme.fontSans
                                                        font.pixelSize: 9
                                                        font.weight: Font.Medium
                                                    }
                                                }
                                            }

                                            MouseArea {
                                                id: evHeadM
                                                anchors.fill: parent
                                                hoverEnabled: true
                                                cursorShape: Qt.PointingHandCursor
                                                onEntered: Core.playSound("hover", 0)
                                                onClicked: {
                                                    qsRoot.expandedSoundKey = evCard.expanded ? "" : evCard.modelData.key;
                                                    Core.playSound("tileClick", 0);
                                                }
                                            }
                                        }

                                        Rectangle {
                                            Layout.preferredWidth: 38
                                            Layout.preferredHeight: 22
                                            radius: 11
                                            color: evCard.checked ? Theme.primary : Theme.surfaceContainerHighest
                                            Behavior on color { ColorAnimation { duration: Motion.fast } }

                                            Rectangle {
                                                width: 16
                                                height: 16
                                                radius: 8
                                                anchors.verticalCenter: parent.verticalCenter
                                                x: evCard.checked ? (parent.width - width - 3) : 3
                                                color: evCard.checked ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                                Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                            }

                                            MouseArea {
                                                anchors.fill: parent
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: {
                                                    const next = !evCard.checked;
                                                    Core.dispatch("sound.setEventEnabled", { event: evCard.modelData.key, enabled: next });
                                                    Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                                                }
                                            }
                                        }
                                    }

                                    // Expandable per-sound Volume & Pitch drawer
                                    ColumnLayout {
                                        visible: evCard.expanded
                                        Layout.fillWidth: true
                                        Layout.leftMargin: 4
                                        Layout.rightMargin: 4
                                        Layout.bottomMargin: 2
                                        spacing: 6
                                        opacity: evCard.checked ? 1.0 : 0.45

                                        // Volume slider
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 1
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: "Volume"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                                                Item { Layout.fillWidth: true }
                                                Text {
                                                    text: Math.round(evCard.evVol * 100) + "%"
                                                    color: Math.abs(evCard.evVol - 1.0) > 0.015 ? Theme.primary : Theme.fgSurface
                                                    font.family: Theme.fontMono
                                                    font.pixelSize: 10
                                                    font.weight: Font.DemiBold
                                                }
                                            }
                                            MiniTuneSlider {
                                                from: 0.0
                                                to: 1.5
                                                stepSize: 0.05
                                                value: evCard.evVol
                                                onDraggingChanged: active => qsRoot._soundSliderDragging = active
                                                onValueEdited: v => {
                                                    Core.dispatch("sound.setEventTuning", { event: evCard.modelData.key, volume: v });
                                                    if (evCard.checked) qsRoot.previewTunedSound(evCard.modelData.preview, evCard.modelData.pval);
                                                }
                                            }
                                        }

                                        // Pitch slider (-12 st .. +12 st, centered at 0 st)
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 1
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: "Pitch"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                                                Item { Layout.fillWidth: true }
                                                Text {
                                                    text: qsRoot.formatSemitones(evCard.evSt)
                                                    color: Math.abs(evCard.evPitch - 1.0) > 0.015 ? Theme.primary : Theme.fgSurface
                                                    font.family: Theme.fontMono
                                                    font.pixelSize: 10
                                                    font.weight: Font.DemiBold
                                                }
                                            }
                                            MiniTuneSlider {
                                                from: -12.0
                                                to: 12.0
                                                stepSize: 0.5
                                                value: evCard.evSt
                                                showCenterMark: true
                                                onDraggingChanged: active => qsRoot._soundSliderDragging = active
                                                onValueEdited: st => {
                                                    Core.dispatch("sound.setEventTuning", {
                                                        event: evCard.modelData.key,
                                                        pitch: qsRoot.semitonesToPitch(st)
                                                    });
                                                    if (evCard.checked) qsRoot.previewTunedSound(evCard.modelData.preview, evCard.modelData.pval);
                                                }
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: evCard.modelData.lowHint; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                Item { Layout.fillWidth: true }
                                                Text { text: evCard.modelData.highHint; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                            }
                                        }

                                        // Wood cursor glide surface roughness slider (0% Smooth .. 100% Textured)
                                        ColumnLayout {
                                            visible: evCard.modelData.key === "mouseMove"
                                            Layout.fillWidth: true
                                            spacing: 1

                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: "Roughness"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                                                Item { Layout.fillWidth: true }
                                                Text {
                                                    text: Math.round(qsRoot.soundsGlideRoughness * 100) + "%"
                                                    color: qsRoot.isGlideCustom ? Theme.primary : Theme.fgSurface
                                                    font.family: Theme.fontMono
                                                    font.pixelSize: 10
                                                    font.weight: Font.DemiBold
                                                }
                                            }
                                            MiniTuneSlider {
                                                from: 0.0
                                                to: 1.0
                                                stepSize: 0.05
                                                value: qsRoot.soundsGlideRoughness
                                                onDraggingChanged: active => qsRoot._soundSliderDragging = active
                                                onValueEdited: v => {
                                                    Core.dispatch("sound.setGlideRoughness", { roughness: v });
                                                }
                                            }
                                            RowLayout {
                                                Layout.fillWidth: true
                                                Text { text: "Smooth"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                Item { Layout.fillWidth: true }
                                                Text { text: "Textured"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                            }
                                        }

                                        // Scroll-wheel dedicated mechanical controls
                                        ColumnLayout {
                                            visible: evCard.modelData.key === "scrollWheel"
                                            Layout.fillWidth: true
                                            Layout.topMargin: 2
                                            spacing: 6

                                            Rectangle {
                                                Layout.fillWidth: true
                                                Layout.preferredHeight: 1
                                                color: Theme.alpha(Theme.outlineVariant, 0.28)
                                            }

                                            // Wheel mechanism style pills
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 4
                                                Text {
                                                    text: "Wheel mechanism"
                                                    color: Theme.fgSurfaceVariant
                                                    font.family: Theme.fontSans
                                                    font.pixelSize: 10
                                                }
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    spacing: 4
                                                    Repeater {
                                                        model: [
                                                            { id: "ratchet", label: "Ratchet" },
                                                            { id: "crown",   label: "Crown" },
                                                            { id: "detent",  label: "Detent" },
                                                            { id: "crisp",   label: "Crisp" }
                                                        ]
                                                        delegate: Rectangle {
                                                            id: qsScrStylePill
                                                            required property var modelData
                                                            readonly property bool sel: qsRoot.soundsScrollStyle === modelData.id
                                                            Layout.fillWidth: true
                                                            Layout.preferredHeight: 24
                                                            radius: 12
                                                            color: sel
                                                                ? Theme.primary
                                                                : (qsScrStyleM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                                                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                                                            Text {
                                                                anchors.centerIn: parent
                                                                text: qsScrStylePill.modelData.label
                                                                color: qsScrStylePill.sel ? Theme.fgPrimary : Theme.fgSurface
                                                                font.family: Theme.fontSans
                                                                font.pixelSize: 9
                                                                font.weight: qsScrStylePill.sel ? Font.DemiBold : Font.Medium
                                                            }
                                                            MouseArea {
                                                                id: qsScrStyleM
                                                                anchors.fill: parent
                                                                hoverEnabled: true
                                                                cursorShape: Qt.PointingHandCursor
                                                                onClicked: {
                                                                    Core.dispatch("sound.setScrollOptions", { style: qsScrStylePill.modelData.id });
                                                                    if (evCard.checked) Core.playSound("scrollWheel", 1.0);
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            // Clickiness slider
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 1
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text { text: "Clickiness"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: Math.round(qsRoot.soundsScrollClickiness * 100) + "%"
                                                        color: Math.abs(qsRoot.soundsScrollClickiness - 0.78) > 0.015 ? Theme.primary : Theme.fgSurface
                                                        font.family: Theme.fontMono
                                                        font.pixelSize: 10
                                                        font.weight: Font.DemiBold
                                                    }
                                                }
                                                MiniTuneSlider {
                                                    from: 0.0; to: 1.0; stepSize: 0.05
                                                    value: qsRoot.soundsScrollClickiness
                                                    onDraggingChanged: active => qsRoot._soundSliderDragging = active
                                                    onValueEdited: v => {
                                                        Core.dispatch("sound.setScrollOptions", { clickiness: v });
                                                        if (evCard.checked) qsRoot.previewTunedSound("scrollWheel", 1.0);
                                                    }
                                                }
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text { text: "Soft"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                    Item { Layout.fillWidth: true }
                                                    Text { text: "Razor"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                }
                                            }

                                            // Decay slider
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 1
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text { text: "Decay"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: Math.round(qsRoot.soundsScrollDecay * 100) + "%"
                                                        color: Math.abs(qsRoot.soundsScrollDecay - 0.22) > 0.015 ? Theme.primary : Theme.fgSurface
                                                        font.family: Theme.fontMono
                                                        font.pixelSize: 10
                                                        font.weight: Font.DemiBold
                                                    }
                                                }
                                                MiniTuneSlider {
                                                    from: 0.0; to: 1.0; stepSize: 0.05
                                                    value: qsRoot.soundsScrollDecay
                                                    onDraggingChanged: active => qsRoot._soundSliderDragging = active
                                                    onValueEdited: v => {
                                                        Core.dispatch("sound.setScrollOptions", { decay: v });
                                                        if (evCard.checked) qsRoot.previewTunedSound("scrollWheel", 1.0);
                                                    }
                                                }
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text { text: "Dry snap"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                    Item { Layout.fillWidth: true }
                                                    Text { text: "Resonant"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                }
                                            }

                                            // Direction pitch separation slider
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 1
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text { text: "Up / down pitch"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: Math.round(qsRoot.soundsScrollDirPitch * 100) + "%"
                                                        color: Math.abs(qsRoot.soundsScrollDirPitch - 0.35) > 0.015 ? Theme.primary : Theme.fgSurface
                                                        font.family: Theme.fontMono
                                                        font.pixelSize: 10
                                                        font.weight: Font.DemiBold
                                                    }
                                                }
                                                MiniTuneSlider {
                                                    from: 0.0; to: 1.0; stepSize: 0.05
                                                    value: qsRoot.soundsScrollDirPitch
                                                    onDraggingChanged: active => qsRoot._soundSliderDragging = active
                                                    onValueEdited: v => {
                                                        Core.dispatch("sound.setScrollOptions", { directionPitch: v });
                                                        if (evCard.checked) {
                                                            qsRoot._scrollDirPreviewUp = !qsRoot._scrollDirPreviewUp;
                                                            qsRoot.previewTunedSound("scrollWheel", qsRoot._scrollDirPreviewUp ? 1.0 : -1.0);
                                                        }
                                                    }
                                                }
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text { text: "Uniform"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                    Item { Layout.fillWidth: true }
                                                    Text { text: "Distinct ↑↓"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                }
                                            }

                                            // Speed accent slider
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 1
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text { text: "Fast-spin accent"; color: Theme.fgSurfaceVariant; font.family: Theme.fontSans; font.pixelSize: 10 }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: Math.round(qsRoot.soundsScrollSpeedAccent * 100) + "%"
                                                        color: Math.abs(qsRoot.soundsScrollSpeedAccent - 0.45) > 0.015 ? Theme.primary : Theme.fgSurface
                                                        font.family: Theme.fontMono
                                                        font.pixelSize: 10
                                                        font.weight: Font.DemiBold
                                                    }
                                                }
                                                MiniTuneSlider {
                                                    from: 0.0; to: 1.0; stepSize: 0.05
                                                    value: qsRoot.soundsScrollSpeedAccent
                                                    onDraggingChanged: active => qsRoot._soundSliderDragging = active
                                                    onValueEdited: v => {
                                                        Core.dispatch("sound.setScrollOptions", { speedAccent: v });
                                                        if (evCard.checked) qsRoot.previewTunedSound("scrollWheel", 1.85);
                                                    }
                                                }
                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    Text { text: "Steady"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                    Item { Layout.fillWidth: true }
                                                    Text { text: "Dynamic"; color: Theme.alpha(Theme.fgSurfaceVariant, 0.72); font.family: Theme.fontSans; font.pixelSize: 9 }
                                                }
                                            }

                                            // Horizontal / tilt wheel toggle
                                            RowLayout {
                                                Layout.fillWidth: true
                                                spacing: 6
                                                Text {
                                                    Layout.fillWidth: true
                                                    text: "Horizontal / tilt wheel"
                                                    color: Theme.fgSurfaceVariant
                                                    font.family: Theme.fontSans
                                                    font.pixelSize: 10
                                                }
                                                Rectangle {
                                                    Layout.preferredWidth: 34
                                                    Layout.preferredHeight: 18
                                                    radius: 9
                                                    color: qsRoot.soundsScrollHorizontal ? Theme.primary : Theme.surfaceContainerHighest
                                                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                                                    Rectangle {
                                                        width: 12; height: 12; radius: 6
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        x: qsRoot.soundsScrollHorizontal ? (parent.width - width - 3) : 3
                                                        color: qsRoot.soundsScrollHorizontal ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                                        Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                                    }
                                                    MouseArea {
                                                        anchors.fill: parent
                                                        cursorShape: Qt.PointingHandCursor
                                                        onClicked: {
                                                            const next = !qsRoot.soundsScrollHorizontal;
                                                            Core.dispatch("sound.setScrollOptions", { horizontal: next });
                                                            Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        // Preview & Reset actions
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6

                                            Text {
                                                visible: evCard.modelData.preview.length === 0
                                                Layout.fillWidth: true
                                                text: "Move cursor to hear live wood tone"
                                                color: Theme.alpha(Theme.fgSurfaceVariant, 0.78)
                                                font.family: Theme.fontSans
                                                font.pixelSize: 9
                                            }

                                            Rectangle {
                                                visible: evCard.modelData.preview.length > 0 && evCard.modelData.key !== "scrollWheel"
                                                Layout.preferredHeight: 22
                                                Layout.preferredWidth: tstTxt.implicitWidth + 16
                                                radius: 11
                                                color: tstM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
                                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                                Text {
                                                    id: tstTxt
                                                    anchors.centerIn: parent
                                                    text: "Preview"
                                                    color: tstM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                                                    font.family: Theme.fontSans
                                                    font.pixelSize: 9
                                                    font.weight: Font.DemiBold
                                                }
                                                MouseArea {
                                                    id: tstM
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: Core.playSound(evCard.modelData.preview, evCard.modelData.pval)
                                                }
                                            }

                                            // Dedicated Up / Down / Spin preview buttons for scroll wheel
                                            RowLayout {
                                                visible: evCard.modelData.key === "scrollWheel"
                                                spacing: 4
                                                Repeater {
                                                    model: [
                                                        { label: "↑ Up",   act: "up" },
                                                        { label: "↓ Down", act: "down" },
                                                        { label: "Spin",   act: "spin" }
                                                    ]
                                                    delegate: Rectangle {
                                                        id: qsScrPrevBtn
                                                        required property var modelData
                                                        Layout.preferredHeight: 22
                                                        Layout.preferredWidth: qsScrPrevLbl.implicitWidth + 12
                                                        radius: 11
                                                        color: qsScrPrevM.containsMouse ? Theme.primaryContainer : Theme.surfaceContainerHigh
                                                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                                                        Text {
                                                            id: qsScrPrevLbl
                                                            anchors.centerIn: parent
                                                            text: qsScrPrevBtn.modelData.label
                                                            color: qsScrPrevM.containsMouse ? Theme.fgPrimaryContainer : Theme.fgSurface
                                                            font.family: Theme.fontSans
                                                            font.pixelSize: 9
                                                            font.weight: Font.DemiBold
                                                        }
                                                        MouseArea {
                                                            id: qsScrPrevM
                                                            anchors.fill: parent
                                                            hoverEnabled: true
                                                            cursorShape: Qt.PointingHandCursor
                                                            onClicked: {
                                                                if (qsScrPrevBtn.modelData.act === "up") Core.playSound("scrollWheel", 1.0);
                                                                else if (qsScrPrevBtn.modelData.act === "down") Core.playSound("scrollWheel", -1.0);
                                                                else qsRoot.previewScrollSpin();
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            Item { visible: evCard.modelData.preview.length > 0; Layout.fillWidth: true }

                                            Rectangle {
                                                visible: evCard.tuned
                                                Layout.preferredHeight: 22
                                                Layout.preferredWidth: rstOneTxt.implicitWidth + 14
                                                radius: 11
                                                color: rstOneM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                                                Text {
                                                    id: rstOneTxt
                                                    anchors.centerIn: parent
                                                    text: "Reset"
                                                    color: Theme.fgSurfaceVariant
                                                    font.family: Theme.fontSans
                                                    font.pixelSize: 9
                                                    font.weight: Font.Medium
                                                }
                                                MouseArea {
                                                    id: rstOneM
                                                    anchors.fill: parent
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: {
                                                        Core.dispatch("sound.resetEventTuning", { event: evCard.modelData.key });
                                                        if (evCard.modelData.preview.length > 0) {
                                                            Core.playSound(evCard.modelData.preview, evCard.modelData.pval);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Smart Muting Card
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: sndMuteCol.implicitHeight + 22
                    radius: 20
                    color: Theme.surfaceContainerHigh

                    ColumnLayout {
                        id: sndMuteCol
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 8

                        Text {
                            text: "Smart muting"
                            color: Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            Text {
                                Layout.fillWidth: true
                                text: "Mute in fullscreen"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.Medium
                            }
                            Rectangle {
                                Layout.preferredWidth: 38
                                Layout.preferredHeight: 22
                                radius: 11
                                color: qsRoot.soundsMuteFullscreen ? Theme.primary : Theme.surfaceContainerHighest
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Rectangle {
                                    width: 16; height: 16; radius: 8
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: qsRoot.soundsMuteFullscreen ? (parent.width - width - 3) : 3
                                    color: qsRoot.soundsMuteFullscreen ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                    Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        const next = !qsRoot.soundsMuteFullscreen;
                                        Core.dispatch("sound.setMuteOptions", { muteInFullscreen: next });
                                        Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                                    }
                                }
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            Text {
                                Layout.fillWidth: true
                                text: "Mute in Do Not Disturb"
                                color: Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.Medium
                            }
                            Rectangle {
                                Layout.preferredWidth: 38
                                Layout.preferredHeight: 22
                                radius: 11
                                color: qsRoot.soundsMuteDnd ? Theme.primary : Theme.surfaceContainerHighest
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Rectangle {
                                    width: 16; height: 16; radius: 8
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: qsRoot.soundsMuteDnd ? (parent.width - width - 3) : 3
                                    color: qsRoot.soundsMuteDnd ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                    Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        const next = !qsRoot.soundsMuteDnd;
                                        Core.dispatch("sound.setMuteOptions", { muteInDnd: next });
                                        Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── Screen Capture Subpage ──
        Flickable {
            id: screenshotSubFlick
            visible: qsRoot.activePage === "screenshot"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(500, screenshotSubCol.implicitHeight)
            contentHeight: screenshotSubCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds

            ColumnLayout {
                id: screenshotSubCol
                width: screenshotSubFlick.width
                spacing: 8

                // Quick launch actions (Screenshot / Record / Color picker)
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: [
                            { mode: "screenshot", label: "Screenshot", primary: true },
                            { mode: "record", label: "Record", primary: false },
                            { mode: "colorpicker", label: "Pick color", primary: false }
                        ]
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            Layout.preferredHeight: 34
                            radius: 17
                            color: modelData.primary
                                ? (qsCapM.containsMouse ? Qt.lighter(Theme.primary, 1.08) : Theme.primary)
                                : (qsCapM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh)
                            scale: qsCapM.pressed ? 0.94 : 1.0
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                            Behavior on scale { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }

                            Text {
                                anchors.centerIn: parent
                                text: modelData.label
                                color: modelData.primary ? Theme.fgPrimary : Theme.fgSurface
                                font.family: Theme.fontSans
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                            MouseArea {
                                id: qsCapM
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: Core.playSound("hover", 0)
                                onClicked: {
                                    Core.playSound("tileClick", 0);
                                    qsRoot.requestCapture(modelData.mode);
                                }
                            }
                        }
                    }
                }

                // Instant screenshot on release
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 44
                    radius: 16
                    color: Theme.surfaceContainerHigh
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 8
                        Text {
                            Layout.fillWidth: true
                            text: "Instant screenshot"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                        Rectangle {
                            Layout.preferredWidth: 40
                            Layout.preferredHeight: 22
                            radius: 11
                            color: qsRoot.screenshotInstant ? Theme.primary : Theme.surfaceContainerHighest
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                            Rectangle {
                                width: 16; height: 16; radius: 8
                                anchors.verticalCenter: parent.verticalCenter
                                x: qsRoot.screenshotInstant ? (parent.width - width - 3) : 3
                                color: qsRoot.screenshotInstant ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                            }
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const next = !qsRoot.screenshotInstant;
                            Core.dispatch("config.set", { screenshotInstant: next });
                            Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                        }
                    }
                }

                // Copy to clipboard
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 44
                    radius: 16
                    color: Theme.surfaceContainerHigh
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 8
                        Text {
                            Layout.fillWidth: true
                            text: "Copy to clipboard"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                        Rectangle {
                            Layout.preferredWidth: 40
                            Layout.preferredHeight: 22
                            radius: 11
                            color: qsRoot.screenshotCopyClip ? Theme.primary : Theme.surfaceContainerHighest
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                            Rectangle {
                                width: 16; height: 16; radius: 8
                                anchors.verticalCenter: parent.verticalCenter
                                x: qsRoot.screenshotCopyClip ? (parent.width - width - 3) : 3
                                color: qsRoot.screenshotCopyClip ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                            }
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const next = !qsRoot.screenshotCopyClip;
                            Core.dispatch("config.set", { screenshotCopyClipboard: next });
                            Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                        }
                    }
                }

                // Window snapping
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 44
                    radius: 16
                    color: Theme.surfaceContainerHigh
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        spacing: 8
                        Text {
                            Layout.fillWidth: true
                            text: "Window snapping"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                        Rectangle {
                            Layout.preferredWidth: 40
                            Layout.preferredHeight: 22
                            radius: 11
                            color: qsRoot.screenshotWindowSnap ? Theme.primary : Theme.surfaceContainerHighest
                            Behavior on color { ColorAnimation { duration: Motion.fast } }
                            Rectangle {
                                width: 16; height: 16; radius: 8
                                anchors.verticalCenter: parent.verticalCenter
                                x: qsRoot.screenshotWindowSnap ? (parent.width - width - 3) : 3
                                color: qsRoot.screenshotWindowSnap ? Theme.fgPrimary : Theme.fgSurfaceVariant
                                Behavior on x { SpringAnimation { spring: Motion.spatialSpring; damping: Motion.spatialDamping } }
                            }
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            const next = !qsRoot.screenshotWindowSnap;
                            Core.dispatch("config.set", { screenshotWindowSnap: next });
                            Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                        }
                    }
                }

                // Capture delay chips
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 44
                    radius: 16
                    color: Theme.surfaceContainerHigh
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 10
                        spacing: 6
                        Text {
                            Layout.fillWidth: true
                            text: "Delay"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                        Repeater {
                            model: [0, 2, 3, 5, 10]
                            delegate: Rectangle {
                                required property int modelData
                                readonly property bool sel: qsRoot.screenshotDelaySec === modelData
                                Layout.preferredHeight: 24
                                Layout.preferredWidth: qsDlTxt.implicitWidth + 12
                                radius: 12
                                color: sel ? Theme.primaryContainer : Theme.surfaceContainerHighest
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Text {
                                    id: qsDlTxt
                                    anchors.centerIn: parent
                                    text: modelData === 0 ? "Off" : (modelData + "s")
                                    color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                    font.weight: sel ? Font.DemiBold : Font.Medium
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        Core.playSound("tileClick", 0);
                                        Core.dispatch("config.set", { screenshotDelaySec: modelData });
                                    }
                                }
                            }
                        }
                    }
                }

                // Image format chips
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 44
                    radius: 16
                    color: Theme.surfaceContainerHigh
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 10
                        spacing: 6
                        Text {
                            Layout.fillWidth: true
                            text: "Format"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                        Repeater {
                            model: ["png", "jpg", "webp"]
                            delegate: Rectangle {
                                required property string modelData
                                readonly property bool sel: qsRoot.screenshotFormat === modelData
                                Layout.preferredHeight: 24
                                Layout.preferredWidth: 46
                                radius: 12
                                color: sel ? Theme.primaryContainer : Theme.surfaceContainerHighest
                                Behavior on color { ColorAnimation { duration: Motion.fast } }
                                Text {
                                    anchors.centerIn: parent
                                    text: modelData.toUpperCase()
                                    color: sel ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                                    font.family: Theme.fontMono
                                    font.pixelSize: 10
                                    font.weight: sel ? Font.DemiBold : Font.Medium
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        Core.playSound("tileClick", 0);
                                        Core.dispatch("config.set", { screenshotFormat: modelData });
                                    }
                                }
                            }
                        }
                    }
                }

                // Selection keys
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 44
                    radius: 16
                    color: Theme.surfaceContainerHigh
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 10
                        spacing: 8
                        Text {
                            Layout.fillWidth: true
                            text: "Selection keys"
                            color: Theme.fgSurface
                            font.family: Theme.fontSans
                            font.pixelSize: 12
                            font.weight: Font.Medium
                        }
                        Rectangle {
                            Layout.preferredHeight: 24
                            Layout.preferredWidth: qsMkTxt.implicitWidth + 16
                            radius: 12
                            color: Theme.primaryContainer
                            Text {
                                id: qsMkTxt
                                anchors.centerIn: parent
                                text: qsRoot.screenshotMoveKey === "ctrl" ? "Ctrl: Move · Shift: 1:1" : "Shift: Move · Ctrl: 1:1"
                                color: Theme.fgPrimaryContainer
                                font.family: Theme.fontMono
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    Core.playSound("tileClick", 0);
                                    Core.dispatch("config.set", { screenshotMoveKey: qsRoot.screenshotMoveKey === "ctrl" ? "shift" : "ctrl" });
                                }
                            }
                        }
                    }
                }

                // Crosshair & Loupe compact toggles
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 40
                        radius: 14
                        color: qsRoot.screenshotShowCrosshair ? Theme.primaryContainer : Theme.surfaceContainerHigh
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Text {
                            anchors.centerIn: parent
                            text: "Crosshair"
                            color: qsRoot.screenshotShowCrosshair ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                const next = !qsRoot.screenshotShowCrosshair;
                                Core.dispatch("config.set", { screenshotShowCrosshair: next });
                                Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 40
                        radius: 14
                        color: qsRoot.screenshotShowLoupe ? Theme.primaryContainer : Theme.surfaceContainerHigh
                        Behavior on color { ColorAnimation { duration: Motion.fast } }
                        Text {
                            anchors.centerIn: parent
                            text: "Pixel loupe"
                            color: qsRoot.screenshotShowLoupe ? Theme.fgPrimaryContainer : Theme.fgSurfaceVariant
                            font.family: Theme.fontSans
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                const next = !qsRoot.screenshotShowLoupe;
                                Core.dispatch("config.set", { screenshotShowLoupe: next });
                                Core.playSound("toggleSwitch", next ? 1.0 : 0.0);
                            }
                        }
                    }
                }

                // Save folder
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 38
                    radius: 14
                    color: Theme.surfaceContainerHigh
                    border.width: qsShotDirInput.activeFocus ? 1.5 : 1
                    border.color: qsShotDirInput.activeFocus ? Theme.primary : Theme.alpha(Theme.outlineVariant, 0.35)
                    TextInput {
                        id: qsShotDirInput
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 12
                        verticalAlignment: TextInput.AlignVCenter
                        color: Theme.fgSurface
                        font.family: Theme.fontMono
                        font.pixelSize: 11
                        clip: true
                        text: qsRoot.screenshotDir
                        onEditingFinished: {
                            const v = text.trim();
                            Core.dispatch("config.set", { screenshotDir: v.length > 0 ? v : "~/Pictures/Screenshots" });
                        }
                        Keys.onReturnPressed: {
                            focus = false;
                            editingFinished();
                        }
                    }
                }

                // Link to full Screenshots settings tab
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 34
                    radius: 17
                    color: qsMoreShotM.containsMouse ? Theme.surfaceContainerHighest : Theme.surfaceContainerHigh
                    Behavior on color { ColorAnimation { duration: Motion.fast } }
                    Text {
                        anchors.centerIn: parent
                        text: "All screenshot settings →"
                        color: Theme.primary
                        font.family: Theme.fontSans
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                    }
                    MouseArea {
                        id: qsMoreShotM
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onEntered: Core.playSound("hover", 0)
                        onClicked: {
                            Core.playSound("tileClick", 0);
                            qsRoot.openSettings("screenshots");
                        }
                    }
                }
            }
        }

        // ── System Monitor Subpage ──
        SystemMonitorPage {
            visible: qsRoot.activePage === "sysmon"
            Layout.fillWidth: true
        }

        // ── Plugin Quick Settings Menu Subpage ──
        PluginQsMenuSlot {
            slotRef: qsRoot.activePage.startsWith("plugin:") ? qsRoot.activePage : ""
            active: qsRoot.visible && qsRoot.activePage.startsWith("plugin:")
        }
    }
}
