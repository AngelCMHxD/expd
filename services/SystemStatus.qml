pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower
import Quickshell.Services.Pipewire
import "../theme"

Singleton {
    id: root

    // Clock
    property string timeShort: ""
    property string dateShort: ""
    property string dayNumber: ""
    property string weekdayFull: ""
    property string monthDay: ""
    property int currentYear: new Date().getFullYear()
    property int currentMonth: new Date().getMonth() // 0..11
    property int currentDay: new Date().getDate()

    function refreshClock() {
        const now = new Date();
        timeShort = Qt.formatDateTime(now, ShellState.use24HourClock ? "HH:mm" : "h:mm AP");
        dateShort = Qt.formatDateTime(now, "ddd, MMM d");
        dayNumber = Qt.formatDateTime(now, "d");
        weekdayFull = Qt.formatDateTime(now, "dddd");
        monthDay = Qt.formatDateTime(now, "MMMM d");
        currentYear = now.getFullYear();
        currentMonth = now.getMonth();
        currentDay = now.getDate();
    }

    Connections {
        target: ShellState
        function onUse24HourClockChanged() {
            root.refreshClock();
        }
    }

    Component.onCompleted: refreshClock()

    Timer {
        interval: 1000
        running: true
        repeat: true
        onTriggered: root.refreshClock()
    }

    // Battery (UPower) + Low / Critical warning notifications
    readonly property bool hasBattery: UPower.displayDevice && UPower.displayDevice.isLaptopBattery
    readonly property int batteryPercent: UPower.displayDevice ? Math.round(UPower.displayDevice.percentage * 100) : 100
    readonly property bool batteryCharging: UPower.displayDevice
        ? (UPower.displayDevice.state === UPowerDeviceState.Charging || UPower.displayDevice.state === UPowerDeviceState.FullyCharged)
        : false

    property bool _warnedLow: false
    property bool _warnedCrit: false

    function checkBatteryWarnings() {
        if (!hasBattery || !ShellState.ready) return;
        if (!ShellState.batteryAlertsEnabled) return;
        if (batteryCharging || batteryPercent > ShellState.batteryWarnThreshold) {
            _warnedLow = false;
            _warnedCrit = false;
            return;
        }
        if (batteryPercent <= ShellState.batteryCriticalThreshold && !_warnedCrit) {
            _warnedCrit = true;
            _warnedLow = true;
            Notifications.pushMock(JSON.stringify({
                appName: "Battery",
                appIcon: "battery-caution",
                summary: "Critical battery (" + batteryPercent + "%)",
                body: "Plug in your charger immediately to avoid shutdown."
            }));
        } else if (batteryPercent <= ShellState.batteryWarnThreshold && !_warnedLow) {
            _warnedLow = true;
            Notifications.pushMock(JSON.stringify({
                appName: "Battery",
                appIcon: "battery-low",
                summary: "Low battery (" + batteryPercent + "%)",
                body: "Connect your charger soon."
            }));
        }
    }

    onBatteryPercentChanged: checkBatteryWarnings()
    onBatteryChargingChanged: checkBatteryWarnings()

    // Audio (PipeWire)
    PwObjectTracker {
        objects: [Pipewire.defaultAudioSink, Pipewire.defaultAudioSource]
    }

    readonly property real volume: (Pipewire.defaultAudioSink && Pipewire.defaultAudioSink.audio)
        ? Pipewire.defaultAudioSink.audio.volume : 0
    readonly property bool muted: (Pipewire.defaultAudioSink && Pipewire.defaultAudioSink.audio)
        ? Pipewire.defaultAudioSink.audio.muted : false
    readonly property real micVolume: (Pipewire.defaultAudioSource && Pipewire.defaultAudioSource.audio)
        ? Pipewire.defaultAudioSource.audio.volume : 0
    readonly property bool micMuted: (Pipewire.defaultAudioSource && Pipewire.defaultAudioSource.audio)
        ? Pipewire.defaultAudioSource.audio.muted : false

    // Built-in Audio Mixer state (outputs, inputs, per-app streams via pactl JSON)
    property var audioSinks: []
    property var audioSources: []
    property var audioApps: []

    function setVolume(val) {
        const clamped = Math.max(0, Math.min(1.0, val));
        try {
            const sink = Pipewire.defaultAudioSink;
            if (sink && sink.ready && sink.audio) {
                sink.audio.volume = clamped;
                if (clamped > 0 && sink.audio.muted) sink.audio.muted = false;
                return;
            }
        } catch (e) {}
        Quickshell.execDetached(["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", Math.round(clamped * 100) + "%"]);
    }

    function setMicVolume(val) {
        const clamped = Math.max(0, Math.min(1.0, val));
        try {
            const src = Pipewire.defaultAudioSource;
            if (src && src.ready && src.audio) {
                src.audio.volume = clamped;
                if (clamped > 0 && src.audio.muted) src.audio.muted = false;
                return;
            }
        } catch (e) {}
        Quickshell.execDetached(["wpctl", "set-volume", "@DEFAULT_AUDIO_SOURCE@", Math.round(clamped * 100) + "%"]);
    }

    function toggleMute() {
        try {
            const sink = Pipewire.defaultAudioSink;
            if (sink && sink.ready && sink.audio) {
                sink.audio.muted = !sink.audio.muted;
                return;
            }
        } catch (e) {}
        Quickshell.execDetached(["wpctl", "set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
    }

    function toggleMicMute() {
        try {
            const src = Pipewire.defaultAudioSource;
            if (src && src.ready && src.audio) {
                src.audio.muted = !src.audio.muted;
                return;
            }
        } catch (e) {}
        Quickshell.execDetached(["wpctl", "set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]);
    }

    Process {
        id: audioDetailsProc
        command: [
            "python3", "-c",
            "import json, subprocess\n" +
            "def run(cmd):\n" +
            "    try: return subprocess.check_output(cmd, text=True, stderr=subprocess.DEVNULL).strip()\n" +
            "    except Exception: return ''\n" +
            "def jrun(cmd):\n" +
            "    out = run(cmd)\n" +
            "    try: return json.loads(out) if out else []\n" +
            "    except Exception: return []\n" +
            "def avg_vol(v):\n" +
            "    if not isinstance(v, dict) or not v: return 0.0\n" +
            "    vals = [int(str(ch.get('value_percent','0%')).replace('%','')) for ch in v.values() if isinstance(ch, dict)]\n" +
            "    return round(min(1.5, max(0.0, (sum(vals)/len(vals))/100.0)), 3) if vals else 0.0\n" +
            "def_sink = run(['pactl', 'get-default-sink'])\n" +
            "def_src = run(['pactl', 'get-default-source'])\n" +
            "sinks = [{'name': s.get('name',''), 'description': s.get('description') or s.get('name','Output'), 'isDefault': s.get('name') == def_sink, 'muted': bool(s.get('mute')), 'volume': avg_vol(s.get('volume'))} for s in jrun(['pactl','-f','json','list','sinks'])]\n" +
            "sources = [{'name': s.get('name',''), 'description': s.get('description') or s.get('name','Input'), 'isDefault': s.get('name') == def_src, 'muted': bool(s.get('mute')), 'volume': avg_vol(s.get('volume'))} for s in jrun(['pactl','-f','json','list','sources']) if not str(s.get('name','')).endswith('.monitor')]\n" +
            "apps = []\n" +
            "for a in jrun(['pactl','-f','json','list','sink-inputs']):\n" +
            "    p = a.get('properties') or {}\n" +
            "    name = p.get('application.name') or p.get('media.name') or 'Audio stream'\n" +
            "    media = p.get('media.name') or ''\n" +
            "    apps.append({'id': a.get('index', -1), 'name': name, 'media': media if media != name else '', 'muted': bool(a.get('mute')), 'volume': avg_vol(a.get('volume'))})\n" +
            "print(json.dumps({'sinks': sinks, 'sources': sources, 'apps': apps}))"
        ]
        stdout: SplitParser {
            onRead: line => {
                if (!line || !line.trim()) return;
                try {
                    const data = JSON.parse(line);
                    root.audioSinks = Array.isArray(data.sinks) ? data.sinks : [];
                    root.audioSources = Array.isArray(data.sources) ? data.sources : [];
                    root.audioApps = Array.isArray(data.apps) ? data.apps : [];
                } catch (e) {
                    console.warn("SystemStatus: audio JSON parse error:", e);
                }
            }
        }
    }

    Timer {
        id: refreshAudioSoon
        interval: 260
        onTriggered: root.refreshAudioDetails()
    }

    function refreshAudioDetails() {
        if (!audioDetailsProc.running) audioDetailsProc.running = true;
    }

    function setDefaultSink(sinkName) {
        if (!sinkName) return;
        Quickshell.execDetached(["pactl", "set-default-sink", sinkName]);
        refreshAudioSoon.restart();
    }

    function setDefaultSource(sourceName) {
        if (!sourceName) return;
        Quickshell.execDetached(["pactl", "set-default-source", sourceName]);
        refreshAudioSoon.restart();
    }

    function setAppVolume(inputId, val) {
        const clamped = Math.max(0, Math.min(1.0, val));
        const pct = Math.round(clamped * 100);
        // Optimistic update so slider drags smoothly
        root.audioApps = root.audioApps.map(a => a.id === inputId
            ? Object.assign({}, a, { volume: clamped, muted: clamped > 0 ? false : a.muted })
            : a);
        Quickshell.execDetached(["pactl", "set-sink-input-volume", String(inputId), pct + "%"]);
        if (clamped > 0) {
            Quickshell.execDetached(["pactl", "set-sink-input-mute", String(inputId), "0"]);
        }
    }

    function toggleAppMute(inputId) {
        root.audioApps = root.audioApps.map(a => a.id === inputId
            ? Object.assign({}, a, { muted: !a.muted })
            : a);
        Quickshell.execDetached(["pactl", "set-sink-input-mute", String(inputId), "toggle"]);
        refreshAudioSoon.restart();
    }

    // Brightness (instant udevadm + sysfs FileView + brightnessctl)
    property real brightness: 0.6
    property bool hasBrightness: false
    property string backlightDir: ""
    property int maxBrightness: 100

    Process {
        id: blDetectProc
        command: ["sh", "-c", "d=$(ls -d /sys/class/backlight/* 2>/dev/null | head -n1); [ -n \"$d\" ] && printf '%s|%s\\n' \"$d\" \"$(cat \"$d/max_brightness\")\""]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const parts = line.trim().split("|");
                if (parts.length === 2 && parts[0]) {
                    root.backlightDir = parts[0];
                    root.maxBrightness = Math.max(1, parseInt(parts[1], 10) || 100);
                    root.hasBrightness = true;
                }
            }
        }
    }

    FileView {
        id: blFile
        path: root.backlightDir ? (root.backlightDir + "/brightness") : ""
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            const raw = parseInt(text().trim(), 10);
            if (!isNaN(raw) && root.maxBrightness > 0) {
                root.brightness = Math.max(0.01, Math.min(1.0, raw / root.maxBrightness));
            }
        }
    }

    Process {
        id: brightReadProc
        command: ["brightnessctl", "-m", "-c", "backlight"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const parts = line.trim().split(",");
                if (parts.length >= 4) {
                    const pct = parseInt(parts[3].replace("%", ""), 10);
                    if (!isNaN(pct)) {
                        root.brightness = Math.max(0.01, Math.min(1.0, pct / 100.0));
                        root.hasBrightness = true;
                    }
                }
            }
        }
    }

    Process {
        id: brightMonitorProc
        command: ["udevadm", "monitor", "--udev", "--subsystem-match=backlight"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                if (line.indexOf("change") !== -1) {
                    if (root.backlightDir) blFile.reload();
                    else if (!brightReadProc.running) brightReadProc.running = true;
                }
            }
        }
    }

    function setBrightness(val) {
        const pct = Math.max(2, Math.min(100, Math.round(val * 100)));
        brightness = pct / 100.0;
        Quickshell.execDetached(["brightnessctl", "-c", "backlight", "set", pct + "%"]);
    }

    function stepBrightness(deltaPct) {
        const arg = deltaPct >= 0 ? (deltaPct + "%+") : (Math.abs(deltaPct) + "%-");
        Quickshell.execDetached(["brightnessctl", "-c", "backlight", "set", arg]);
    }

    // =========================================================================
    // Wi-Fi & Ethernet (nmcli status + network list + connect/disconnect)
    // =========================================================================
    property bool hasWifi: true
    property bool wifiEnabled: true
    property bool wifiConnected: true
    property string wifiSsid: ""
    property int wifiSignal: 100
    property var wifiNetworks: []
    property bool wifiScanning: false
    property string wifiStatusMsg: ""
    property string wifiConnectingSsid: ""
    property bool wifiHotspotActive: false
    property string wifiHotspotSsid: ""
    property string wifiHotspotPassword: ""
    property string wifiHotspotConName: ""
    property bool wifiHotspotBusy: false

    property bool ethernetConnected: false
    property string ethernetDevice: ""
    property string ethernetConnection: ""
    property string ethernetIp: ""
    property string ethernetSpeed: ""
    property var ethernetDevices: []

    function wifiIconForSignal(sig) {
        if (!hasWifi) return ethernetConnected ? "󰈀" : "󰌙";
        if (!wifiEnabled) return "󰤭";
        if (!wifiConnected) return "󰤮";
        if (sig >= 85) return "󰤨";
        if (sig >= 65) return "󰤥";
        if (sig >= 40) return "󰤢";
        return "󰤟";
    }

    function toggleEthernet() {
        if (!ethernetDevice) return;
        const action = ethernetConnected ? "disconnect" : "connect";
        Quickshell.execDetached(["nmcli", "dev", action, ethernetDevice]);
        netRefreshTimer.restart();
    }

    function toggleEthernetDevice(device, currentlyConnected) {
        if (!device) return;
        const action = currentlyConnected ? "disconnect" : "connect";
        Quickshell.execDetached(["nmcli", "dev", action, device]);
        netRefreshTimer.restart();
    }

    Timer {
        id: netRefreshTimer
        interval: 900
        repeat: false
        onTriggered: { if (!wifiProc.running) wifiProc.running = true; }
    }

    property var _wifiBuf: []

    Process {
        id: wifiProc
        command: [
            "sh", "-c",
            "HAS_W=$(nmcli -t -f TYPE dev status 2>/dev/null | grep -qx wifi && echo 1 || echo 0); " +
            "RADIO=$(nmcli radio wifi 2>/dev/null || true); " +
            "WINFO=$(nmcli -t -f ACTIVE,SSID,SIGNAL dev wifi list --rescan no 2>/dev/null | awk -F: '$1==\"yes\"{print $2 \"|\" $3; exit}'); " +
            "WSSID=$(printf '%s' \"$WINFO\" | cut -d'|' -f1); " +
            "WSIG=$(printf '%s' \"$WINFO\" | cut -d'|' -f2); " +
            "HS_ACT=0; HS_CON=''; HS_SSID=''; HS_PSK=''; " +
            "while IFS=: read -r DEV TYPE STATE CON; do " +
            "  if [ \"$TYPE\" = \"wifi\" ] && [ \"$STATE\" = \"connected\" ] && [ -n \"$CON\" ]; then " +
            "    WMODE=$(nmcli -g 802-11-wireless.mode con show \"$CON\" 2>/dev/null || true); " +
            "    if [ \"$WMODE\" = \"ap\" ]; then " +
            "      HS_ACT=1; HS_CON=\"$CON\"; " +
            "      HS_SSID=$(nmcli -g 802-11-wireless.ssid con show \"$CON\" 2>/dev/null | tr '|' ' ' || true); " +
            "      HS_PSK=$(nmcli -s -g 802-11-wireless-security.psk con show \"$CON\" 2>/dev/null | tr '|' ' ' || true); " +
            "      break; " +
            "    fi; " +
            "  fi; " +
            "done <<EOF\n$(nmcli -t -f DEVICE,TYPE,STATE,CONNECTION dev status 2>/dev/null)\nEOF\n" +
            "ETH=$(nmcli -t -f DEVICE,TYPE,STATE,CONNECTION dev status 2>/dev/null | awk -F: '$2==\"ethernet\"{if ($3==\"connected\"){print $1 \"|\" $3 \"|\" $4; found=1; exit} if (!first) first=$1 \"|\" $3 \"|\" $4} END{if (!found && first) print first}'); " +
            "ELIST=''; " +
            "while IFS=: read -r d t st con; do " +
            "  if [ \"$t\" = \"ethernet\" ] && [ -n \"$d\" ]; then " +
            "    bus='PCI'; readlink -f \"/sys/class/net/$d/device\" 2>/dev/null | grep -qi usb && bus='USB'; " +
            "    dip=$(nmcli -g IP4.ADDRESS dev show \"$d\" 2>/dev/null | head -n1 | cut -d'/' -f1); " +
            "    dspd=$(cat \"/sys/class/net/$d/speed\" 2>/dev/null || true); " +
            "    [ -n \"$ELIST\" ] && ELIST=\"$ELIST;\"; " +
            "    ELIST=\"$ELIST$d~$st~$con~$bus~$dip~$dspd\"; " +
            "  fi; " +
            "done <<EOF\n$(nmcli -t -f DEVICE,TYPE,STATE,CONNECTION dev status 2>/dev/null)\nEOF\n" +
            "EDEV=$(printf '%s' \"$ETH\" | cut -d'|' -f1); " +
            "ESTATE=$(printf '%s' \"$ETH\" | cut -d'|' -f2); " +
            "ECON=$(printf '%s' \"$ETH\" | cut -d'|' -f3); " +
            "EIP=''; ESPD=''; " +
            "if [ -n \"$EDEV\" ]; then " +
            "  EIP=$(nmcli -g IP4.ADDRESS dev show \"$EDEV\" 2>/dev/null | head -n1 | cut -d'/' -f1); " +
            "  ESPD=$(cat \"/sys/class/net/$EDEV/speed\" 2>/dev/null || true); " +
            "fi; " +
            "printf '%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s|%s\\n' \"$HAS_W\" \"$RADIO\" \"$WSSID\" \"$WSIG\" \"$EDEV\" \"$ESTATE\" \"$ECON\" \"$EIP\" \"$ESPD\" \"$HS_ACT\" \"$HS_CON\" \"$HS_SSID\" \"$HS_PSK\" \"$ELIST\""
        ]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const parts = line.trim().split("|");
                if (parts.length >= 9) {
                    root.hasWifi = parts[0] === "1";
                    root.wifiEnabled = parts[1] === "enabled";
                    root.wifiSsid = parts[2] || "";
                    root.wifiConnected = root.hasWifi && root.wifiEnabled && root.wifiSsid.length > 0;
                    const sig = parseInt(parts[3], 10);
                    if (!isNaN(sig)) root.wifiSignal = sig;

                    root.ethernetDevice = parts[4] || "";
                    root.ethernetConnected = (parts[5] || "") === "connected";
                    root.ethernetConnection = parts[6] || "";
                    root.ethernetIp = parts[7] || "";
                    const spd = parseInt(parts[8] || "", 10);
                    root.ethernetSpeed = (!isNaN(spd) && spd > 0) ? (spd + " Mbps") : "";
                    if (parts.length >= 13) {
                        root.wifiHotspotActive = root.hasWifi && root.wifiEnabled && parts[9] === "1";
                        root.wifiHotspotConName = parts[10] || "";
                        root.wifiHotspotSsid = parts[11] || "";
                        root.wifiHotspotPassword = parts[12] || "";
                    }
                    if (parts.length >= 14) {
                        const rawList = (parts[13] || "").trim();
                        const devs = [];
                        if (rawList.length > 0) {
                            for (const item of rawList.split(";")) {
                                const f = item.split("~");
                                if (f[0]) {
                                    const spd = parseInt(f[5] || "", 10);
                                    devs.push({
                                        device: f[0],
                                        state: f[1] || "disconnected",
                                        connection: f[2] || "",
                                        connected: f[1] === "connected",
                                        bus: f[3] || "PCI",
                                        ip: f[4] || "",
                                        speed: (!isNaN(spd) && spd > 0) ? (spd + " Mbps") : ""
                                    });
                                }
                            }
                        }
                        root.ethernetDevices = devs;
                    }
                }
            }
        }
    }

    Process {
        id: wifiListProc
        stdout: SplitParser {
            onRead: line => {
                // Format: IN-USE:SSID:SIGNAL:SECURITY (note escaped colons in nmcli -t)
                const raw = line.trim();
                if (!raw) return;
                const parts = raw.split(":");
                if (parts.length < 3) return;
                const inUse = parts[0] === "*";
                const security = parts[parts.length - 1];
                const signal = parseInt(parts[parts.length - 2], 10) || 0;
                const ssid = parts.slice(1, parts.length - 2).join(":").trim();
                if (!ssid) return;
                root._wifiBuf.push({
                    ssid: ssid,
                    inUse: inUse,
                    signal: signal,
                    secured: security.length > 0 && security !== "--"
                });
            }
        }
        onExited: {
            // Deduplicate by SSID keeping strongest / connected entry
            const bySsid = {};
            for (const net of root._wifiBuf) {
                const cur = bySsid[net.ssid];
                if (!cur || net.inUse || (!cur.inUse && net.signal > cur.signal)) {
                    bySsid[net.ssid] = net;
                }
            }
            const list = Object.values(bySsid);
            list.sort((a, b) => (b.inUse ? 1 : 0) - (a.inUse ? 1 : 0) || b.signal - a.signal);
            root.wifiNetworks = list.slice(0, 12);
            root._wifiBuf = [];
            root.wifiScanning = false;
        }
    }

    signal wifiPasswordRequired(string ssid)

    Process {
        id: wifiConnectProc
        property string _targetSsid: ""
        property string _errBuf: ""
        stdout: SplitParser {
            onRead: line => { if (line.trim()) root.wifiStatusMsg = line.trim(); }
        }
        stderr: SplitParser {
            onRead: line => {
                const t = line.trim();
                if (t) {
                    wifiConnectProc._errBuf += " " + t;
                    root.wifiStatusMsg = t;
                }
            }
        }
        onExited: code => {
            const ssid = wifiConnectProc._targetSsid;
            const err = wifiConnectProc._errBuf;
            wifiConnectProc._errBuf = "";
            root.wifiConnectingSsid = "";
            if (code === 0) {
                root.wifiStatusMsg = "";
            } else if (ssid && /secrets|psk|password|802-11-wireless-security/i.test(err)) {
                root.wifiStatusMsg = "";
                root.wifiPasswordRequired(ssid);
            }
            refreshStatusSoon.restart();
            refreshWifiNetworks(false);
        }
    }

    function toggleWifi() {
        const next = !wifiEnabled;
        wifiEnabled = next;
        Quickshell.execDetached(["nmcli", "radio", "wifi", next ? "on" : "off"]);
        refreshStatusSoon.restart();
    }

    function refreshWifiNetworks(rescan) {
        if (wifiNetworks.length === 0 && wifiConnected && wifiSsid.length > 0) {
            wifiNetworks = [{
                ssid: wifiSsid,
                inUse: true,
                signal: 100,
                secured: true
            }];
        }
        if (wifiListProc.running) return;
        _wifiBuf = [];
        wifiScanning = Boolean(rescan);
        wifiListProc.command = [
            "nmcli", "-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY",
            "dev", "wifi", "list", "--rescan", rescan ? "yes" : "no"
        ];
        wifiListProc.running = true;
    }

    function connectWifi(ssid, password) {
        if (!ssid) return;
        wifiConnectingSsid = ssid;
        wifiStatusMsg = "Connecting to " + ssid + "...";
        if (wifiConnectProc.running) wifiConnectProc.running = false;
        wifiConnectProc._targetSsid = ssid;
        wifiConnectProc._errBuf = "";
        if (password && password.length > 0) {
            wifiConnectProc.command = ["nmcli", "dev", "wifi", "connect", ssid, "password", password];
        } else {
            // Try saved profile first, then direct connect
            wifiConnectProc.command = ["sh", "-c", "nmcli con up \"$1\" 2>/dev/null || nmcli dev wifi connect \"$1\"", "_", ssid];
        }
        wifiConnectProc.running = true;
    }

    function disconnectWifi(ssid) {
        if (!ssid) return;
        Quickshell.execDetached(["nmcli", "con", "down", ssid]);
        refreshStatusSoon.restart();
        refreshWifiSoon.restart();
    }

    Process {
        id: wifiHotspotProc
        property string _errBuf: ""
        stderr: SplitParser {
            onRead: line => {
                const t = line.trim();
                if (t) wifiHotspotProc._errBuf += (wifiHotspotProc._errBuf ? " " : "") + t;
            }
        }
        onExited: code => {
            root.wifiHotspotBusy = false;
            if (code === 0) {
                root.wifiStatusMsg = "";
            } else if (wifiHotspotProc._errBuf.length > 0) {
                root.wifiStatusMsg = wifiHotspotProc._errBuf;
            } else {
                root.wifiStatusMsg = "Failed to update hotspot";
            }
            wifiHotspotProc._errBuf = "";
            if (!wifiProc.running) wifiProc.running = true;
            refreshStatusSoon.restart();
            refreshWifiSoon.restart();
        }
    }

    function startHotspot(ssid, password) {
        if (!hasWifi || wifiHotspotBusy) return;
        const cleanSsid = (ssid || "").trim();
        const cleanPass = (password || "").trim();
        if (cleanPass.length > 0 && cleanPass.length < 8) {
            wifiStatusMsg = "Hotspot password must be at least 8 characters";
            return;
        }
        wifiStatusMsg = "";
        wifiHotspotBusy = true;
        if (wifiHotspotProc.running) wifiHotspotProc.running = false;
        wifiHotspotProc._errBuf = "";
        // Keep STA Wi-Fi connected by creating/using virtual AP interface ap0 on the same channel
        const script =
            "HS_SSID=\"$1\"; HS_PASS=\"$2\"; " +
            "WDEV=$(nmcli -t -f DEVICE,TYPE,STATE dev status 2>/dev/null | awk -F: '$2==\"wifi\" && $1!=\"ap0\"{print $1; exit}'); " +
            "[ -n \"$WDEV\" ] || { echo 'No Wi-Fi device found' >&2; exit 1; }; " +
            "WSTATE=$(nmcli -t -f DEVICE,STATE dev status 2>/dev/null | awk -F: -v d=\"$WDEV\" '$1==d{print $2; exit}'); " +
            "TARGET=\"$WDEV\"; CONNAME='Hotspot'; BAND_ARGS=''; " +
            "if [ \"$WSTATE\" = \"connected\" ] || ip link show ap0 >/dev/null 2>&1; then " +
            "  NEED_AP=0; NEED_UFW=0; " +
            "  ip link show ap0 >/dev/null 2>&1 || NEED_AP=1; " +
            "  if systemctl is-active --quiet ufw && ! grep -q 'ap0' /etc/ufw/user.rules 2>/dev/null; then NEED_UFW=1; fi; " +
            "  if [ \"$NEED_AP\" = \"1\" ] || [ \"$NEED_UFW\" = \"1\" ]; then " +
            "    pkexec sh -c 'if [ \"$1\" = \"1\" ]; then iw dev \"$2\" interface add ap0 type __ap; fi; if [ \"$3\" = \"1\" ]; then ufw allow in on ap0 && ufw route allow in on ap0; fi' _ \"$NEED_AP\" \"$WDEV\" \"$NEED_UFW\" || exit 1; " +
            "    [ \"$NEED_AP\" = \"1\" ] && sleep 0.6; " +
            "  fi; " +
            "  TARGET='ap0'; CONNAME='Hotspot-AP'; " +
            "  INFO=$(iw dev \"$WDEV\" info 2>/dev/null || true); " +
            "  CHAN=$(printf '%s\\n' \"$INFO\" | awk '/channel [0-9]+/{print $2; exit}'); " +
            "  FREQ=$(printf '%s\\n' \"$INFO\" | sed -n 's/.*(\\([0-9]\\+\\) MHz).*/\\1/p' | head -n1); " +
            "  if [ -n \"$CHAN\" ] && [ -n \"$FREQ\" ]; then " +
            "    if [ \"$FREQ\" -ge 5000 ]; then BAND='a'; else BAND='bg'; fi; " +
            "    BAND_ARGS=\"band $BAND channel $CHAN\"; " +
            "  fi; " +
            "fi; " +
            "set -- nmcli dev wifi hotspot ifname \"$TARGET\" con-name \"$CONNAME\"; " +
            "[ -n \"$HS_SSID\" ] && set -- \"$@\" ssid \"$HS_SSID\"; " +
            "[ -n \"$HS_PASS\" ] && set -- \"$@\" password \"$HS_PASS\"; " +
            "if [ -n \"$BAND_ARGS\" ]; then set -- \"$@\" $BAND_ARGS; fi; " +
            "exec \"$@\"";
        wifiHotspotProc.command = ["sh", "-c", script, "_", cleanSsid, cleanPass];
        wifiHotspotProc.running = true;
    }

    function stopHotspot() {
        if (wifiHotspotBusy) return;
        const conName = wifiHotspotConName.length > 0 ? wifiHotspotConName : "Hotspot";
        wifiStatusMsg = "";
        wifiHotspotBusy = true;
        if (wifiHotspotProc.running) wifiHotspotProc.running = false;
        wifiHotspotProc._errBuf = "";
        wifiHotspotProc.command = ["nmcli", "con", "down", conName];
        wifiHotspotProc.running = true;
    }

    Timer {
        id: refreshWifiSoon
        interval: 900
        onTriggered: root.refreshWifiNetworks(false)
    }

    // =========================================================================
    // Bluetooth (bluetoothctl power + device list + connect/disconnect/scan)
    // =========================================================================
    property bool btAvailable: false
    property bool btPowered: false
    property var btDevices: []
    property string btConnectedName: ""
    property bool btScanning: false
    property string btStatusMsg: ""
    property string btConnectingMac: ""

    property var _btBuf: []

    Process {
        id: btProc
        command: [
            "sh", "-c",
            "info=$(bluetoothctl show 2>/dev/null); " +
            "if echo \"$info\" | grep -q '^Controller '; then avail=1; else avail=0; fi; " +
            "pwr=$(echo \"$info\" | awk '/Powered:/{print $2; exit}'); " +
            "cname=$(bluetoothctl devices Connected 2>/dev/null | awk '$1==\"Device\" && $2 ~ /^([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}$/{$1=\"\"; $2=\"\"; sub(/^  /, \"\"); print; exit}'); " +
            "printf '%s|%s|%s\\n' \"$avail\" \"$pwr\" \"$cname\""
        ]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const parts = line.trim().split("|");
                if (parts.length >= 3) {
                    root.btAvailable = parts[0] === "1";
                    root.btPowered = root.btAvailable && parts[1] === "yes";
                    root.btConnectedName = root.btAvailable ? parts.slice(2).join("|").trim() : "";
                    if (root.btAvailable) {
                        root.btStatusMsg = "";
                    }
                }
            }
        }
    }

    Process {
        id: btListProc
        command: [
            "sh", "-c",
            "conn=$(bluetoothctl devices Connected 2>/dev/null | awk '$1==\"Device\" && $2 ~ /^([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}$/{print $2}'); " +
            "bluetoothctl devices 2>/dev/null | awk '$1==\"Device\" && $2 ~ /^([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}$/{mac=$2; $1=\"\"; $2=\"\"; sub(/^  /, \"\"); print mac \"\\t\" $0}' | " +
            "while IFS=$(printf '\\t') read -r mac name; do " +
            "  [ -z \"$mac\" ] && continue; " +
            "  is_c=0; echo \"$conn\" | grep -qxF \"$mac\" && is_c=1; " +
            "  printf '%s|%s|%s\\n' \"$is_c\" \"$mac\" \"$name\"; " +
            "done"
        ]
        stdout: SplitParser {
            onRead: line => {
                const parts = line.trim().split("|");
                if (parts.length >= 3 && /^([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}$/.test(parts[1])) {
                    root._btBuf.push({
                        connected: parts[0] === "1",
                        mac: parts[1],
                        name: parts.slice(2).join("|") || parts[1]
                    });
                }
            }
        }
        onExited: {
            const list = root._btBuf;
            list.sort((a, b) => (b.connected ? 1 : 0) - (a.connected ? 1 : 0) || a.name.localeCompare(b.name));
            root.btDevices = list.slice(0, 12);
            root._btBuf = [];
        }
    }

    Process {
        id: btScanProc
        command: ["bluetoothctl", "--timeout", "6", "scan", "on"]
        onExited: {
            root.btScanning = false;
            root.refreshBtDevices();
        }
    }

    function toggleBluetooth() {
        if (!btAvailable) {
            btStatusMsg = "No Bluetooth adapter detected";
            Quickshell.execDetached(["sh", "-c", "rfkill unblock bluetooth 2>/dev/null; bluetoothctl power on 2>/dev/null"]);
            refreshStatusSoon.restart();
            return;
        }
        const next = !btPowered;
        btPowered = next;
        btStatusMsg = "";
        if (next) {
            Quickshell.execDetached(["sh", "-c", "rfkill unblock bluetooth 2>/dev/null; bluetoothctl power on"]);
        } else {
            Quickshell.execDetached(["bluetoothctl", "power", "off"]);
        }
        refreshStatusSoon.restart();
        refreshBtSoon.restart();
    }

    function refreshBtDevices() {
        if (!btProc.running) btProc.running = true;
        if (!btAvailable) {
            btDevices = [];
            return;
        }
        if (btListProc.running) return;
        _btBuf = [];
        btListProc.running = true;
    }

    function scanBluetooth() {
        if (!btAvailable || !btPowered || btScanProc.running) return;
        btScanning = true;
        btScanProc.running = true;
    }

    Process {
        id: btConnectProc
        stderr: SplitParser {
            onRead: line => { if (line.trim()) root.btStatusMsg = line.trim(); }
        }
        onExited: code => {
            root.btConnectingMac = "";
            if (code === 0) root.btStatusMsg = "";
            refreshStatusSoon.restart();
            refreshBtDevices();
        }
    }

    function toggleBtDevice(mac, connected) {
        if (!mac) return;
        if (!connected) {
            btConnectingMac = mac;
            const dev = (btDevices || []).find(d => d.mac === mac);
            btStatusMsg = "Connecting to " + (dev ? dev.name : mac) + "...";
        } else {
            btConnectingMac = "";
            btStatusMsg = "";
        }
        if (btConnectProc.running) btConnectProc.running = false;
        btConnectProc.command = ["bluetoothctl", connected ? "disconnect" : "connect", mac];
        btConnectProc.running = true;
    }

    Timer {
        id: refreshBtSoon
        interval: 1200
        onTriggered: root.refreshBtDevices()
    }

    // Fingerprint reader + enrolled finger detection (so systems without fprintd/reader stay clean)
    property bool hasFingerprint: false

    Process {
        id: fprintCheckProc
        command: ["sh", "-c", "command -v fprintd-verify >/dev/null 2>&1 && fprintd-list \"$USER\" 2>/dev/null | grep -q ' - #' && echo 1 || echo 0"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                root.hasFingerprint = line.trim() === "1";
            }
        }
    }

    // Power Profiles Daemon (powerprofilesctl)
    property bool hasPowerProfiles: false
    property string powerProfile: "balanced"
    readonly property string powerProfileLabel: powerProfile === "performance"
        ? "Performance"
        : (powerProfile === "power-saver" ? "Power saver" : "Balanced")

    Process {
        id: ppdProc
        command: ["sh", "-c", "command -v powerprofilesctl >/dev/null 2>&1 && powerprofilesctl get 2>/dev/null || echo ''"]
        running: true
        stdout: SplitParser {
            onRead: line => {
                const p = line.trim();
                if (p === "power-saver" || p === "balanced" || p === "performance") {
                    root.hasPowerProfiles = true;
                    root.powerProfile = p;
                }
            }
        }
    }

    function cyclePowerProfile() {
        if (!hasPowerProfiles) return;
        const order = ["power-saver", "balanced", "performance"];
        const idx = order.indexOf(powerProfile);
        const next = order[(idx + 1) % order.length];
        powerProfile = next;
        Quickshell.execDetached(["powerprofilesctl", "set", next]);
        refreshStatusSoon.restart();
    }

    // Power / session actions
    function lockSession() {
        ShellState.lock();
    }
    function suspendSystem() {
        Quickshell.execDetached(["systemctl", "suspend"]);
    }
    function rebootSystem() {
        Quickshell.execDetached(["systemctl", "reboot"]);
    }
    function poweroffSystem() {
        Quickshell.execDetached(["systemctl", "poweroff"]);
    }

    Timer {
        id: refreshStatusSoon
        interval: 900
        onTriggered: {
            if (!wifiProc.running) wifiProc.running = true;
            if (!btProc.running) btProc.running = true;
            if (!brightReadProc.running) brightReadProc.running = true;
        }
    }

    Timer {
        interval: 6000
        running: true
        repeat: true
        onTriggered: {
            if (!wifiProc.running) wifiProc.running = true;
            if (!btProc.running) btProc.running = true;
            if (!brightReadProc.running) brightReadProc.running = true;
        }
    }
}
