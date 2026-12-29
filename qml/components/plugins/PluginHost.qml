import QtQuick
import "../../theme"

// Builds a scoped per-slot `QtObject` PluginApi for a single mounted plugin instance.
// Does NOT expose raw internal `Core` methods directly to plugins.
Item {
    id: host
    visible: false

    required property string pluginId
    required property string slotId
    required property string slotType // "bar" | "widget" | "qsTile" | "settings"
    property string instanceId: ""

    // Contextual layout metadata passed by TopBar / DesktopWidgets
    property string barPosition: "top"
    property int barHeight: 34
    property string surfaceMode: "default"
    property int pillRadius: Theme.radiusPill
    property int widgetWidth: 244
    property int widgetHeight: 136

    // Popover & tooltip bridge hooks (bound by PluginBarSlot)
    property bool popupOpen: false
    property var popupOpenFn: null
    property var popupCloseFn: null
    property var tooltipShowFn: null
    property var tooltipHideFn: null

    readonly property string _hostNonce: Math.floor(Math.random() * 1000000000).toString(36)

    readonly property var pluginsRoot: Core.plugins || ({})
    readonly property var pluginRecord: {
        const items = pluginsRoot.items;
        if (!items || !pluginId) return null;
        return items[pluginId] || null;
    }
    readonly property int reloadSeq: (pluginRecord && pluginRecord.reloadSeq !== undefined)
        ? Number(pluginRecord.reloadSeq)
        : (pluginsRoot.reloadSeq !== undefined ? Number(pluginsRoot.reloadSeq) : 0)
    readonly property string settingsUrl: pluginRecord ? String(pluginRecord.settingsUrl || "") : ""
    readonly property bool isAvailable: {
        if (!pluginRecord || pluginRecord.status !== "ok") return false;
        if (slotType === "settings") return settingsUrl.length > 0;
        return Boolean(slotRecord);
    }
    readonly property var slotRecord: {
        if (!pluginRecord) return null;
        if (slotType === "settings") return ({ id: "settings", name: String(pluginRecord.name || pluginId) });
        const list = slotType === "bar"
            ? pluginRecord.barSlots
            : (slotType === "qsTile" ? pluginRecord.qsTiles : pluginRecord.widgetSlots);
        if (!list) return null;
        for (let i = 0; i < list.length; i++) {
            if (String(list[i].id || "") === slotId) return list[i];
        }
        return null;
    }
    readonly property string entryUrl: {
        if (slotType === "settings") return settingsUrl;
        return slotRecord ? String(slotRecord.entryUrl || "") : "";
    }
    readonly property string popupUrl: slotRecord ? String(slotRecord.popupUrl || "") : ""
    readonly property string menuEntryUrl: slotRecord ? String(slotRecord.menuEntryUrl || "") : ""
    readonly property var onClickArgs: (slotRecord && slotRecord.onClick !== undefined && slotRecord.onClick !== null)
        ? slotRecord.onClick
        : []
    readonly property string effectiveInstanceId: instanceId.length > 0
        ? instanceId
        : ((slotType === "bar" || slotType === "qsTile") ? ("plugin:" + pluginId + ":" + slotId) : "")

    readonly property var mergedConfig: {
        const out = {};
        if (pluginRecord && pluginRecord.configSchema) {
            const schema = pluginRecord.configSchema;
            for (const k in schema) {
                if (schema[k] && schema[k].default !== undefined) {
                    out[k] = schema[k].default;
                }
            }
        }
        const pCfg = (Core.config && Core.config.plugins) ? Core.config.plugins : ({});
        if (pCfg.settings && pCfg.settings[pluginId]) {
            const g = pCfg.settings[pluginId];
            for (const k in g) out[k] = g[k];
        }
        if (effectiveInstanceId.length > 0 && pCfg.instances && pCfg.instances[effectiveInstanceId]) {
            const inst = pCfg.instances[effectiveInstanceId];
            for (const k in inst) out[k] = inst[k];
        }
        return out;
    }

    property var _pendingRuns: ({})
    property var _pendingHttp: ({})
    property var _pendingPw: ({})
    property var _activeMeters: ({})

    function _cleanupMeters() {
        const keys = Object.keys(_activeMeters);
        if (keys.length === 0) return;
        for (let i = 0; i < keys.length; i++) {
            Core.dispatch("plugin.pw.unsubscribeMeter", { subId: keys[i] });
        }
        _activeMeters = ({});
    }

    onPluginIdChanged: _cleanupMeters()
    onSlotIdChanged: _cleanupMeters()
    Component.onDestruction: _cleanupMeters()

    Connections {
        target: Core
        function onPluginIpcEvent(pid, cmd, args) {
            if (pid === host.pluginId && host.isAvailable) {
                host.api.ipcCalled(cmd, args);
            }
        }
        function onPluginRunResult(runId, pid, ok, exitCode, stdoutText, stderrText) {
            if (pid !== host.pluginId) return;
            const cb = host._pendingRuns[runId];
            if (typeof cb === "function") {
                delete host._pendingRuns[runId];
                cb({ ok: ok, exitCode: exitCode, stdout: stdoutText, stderr: stderrText });
            }
        }
        function onPluginHttpResult(reqId, pid, ok, status, body, error) {
            if (pid !== host.pluginId) return;
            const cb = host._pendingHttp[reqId];
            if (typeof cb === "function") {
                delete host._pendingHttp[reqId];
                let json = null;
                try { json = JSON.parse(body); } catch (e) {}
                cb({ ok: ok, status: status, body: body, json: json, error: error });
            }
        }
        function onPluginPwResult(reqId, pid, ok, data, error) {
            if (pid !== host.pluginId) return;
            const cb = host._pendingPw[reqId];
            if (typeof cb === "function") {
                delete host._pendingPw[reqId];
                cb({ ok: ok, data: data, error: error });
            }
        }
        function onPluginPwMeter(scopedSubId, data) {
            const localSubId = host._activeMeters[scopedSubId];
            if (localSubId !== undefined) {
                host.api.pipewire.meterUpdated(localSubId, data);
            }
        }
        function onPaletteChanged() { host.api.events.themeChanged(); }
        function onUmbrielChanged() { host.api.events.workspaceChanged(); }
        function onMediaChanged() { host.api.events.mediaChanged(); }
    }

    readonly property QtObject api: QtObject {
        signal ipcCalled(string name, var args)

        readonly property string id: host.pluginId
        readonly property string slotId: host.slotId
        readonly property string instanceId: host.effectiveInstanceId
        readonly property var meta: ({
            name: host.pluginRecord ? String(host.pluginRecord.name || host.pluginId) : host.pluginId,
            slotName: host.slotRecord ? String(host.slotRecord.name || host.slotId) : host.slotId,
            version: host.pluginRecord ? String(host.pluginRecord.version || "") : "",
            icon: host.pluginRecord ? String(host.pluginRecord.icon || "") : "",
            apiVersion: host.pluginRecord ? Number(host.pluginRecord.apiVersion || 0) : 0
        })
        readonly property var config: host.mergedConfig
        readonly property var data: {
            if (!host.slotRecord) return ({});
            if (host.slotType === "widget" && host.slotRecord.instanceData && host.slotRecord.instanceData[host.effectiveInstanceId]) {
                return host.slotRecord.instanceData[host.effectiveInstanceId];
            }
            return host.slotRecord.data || ({});
        }
        readonly property string error: {
            if (!host.slotRecord) return "";
            if (host.slotType === "widget" && host.slotRecord.instanceErrors && host.slotRecord.instanceErrors[host.effectiveInstanceId] !== undefined) {
                return String(host.slotRecord.instanceErrors[host.effectiveInstanceId] || "");
            }
            return String(host.slotRecord.error || "");
        }
        readonly property string cacheDir: host.pluginRecord ? String(host.pluginRecord.cacheDir || "") : ""
        readonly property string dataDir: host.pluginRecord ? String(host.pluginRecord.dataDir || "") : ""
        readonly property bool popupOpen: host.popupOpen
        readonly property var theme: Theme
        readonly property var system: ({
            isDark: Boolean(Theme.darkMode)
        })
        readonly property QtObject events: QtObject {
            signal themeChanged()
            signal workspaceChanged()
            signal mediaChanged()
        }
        readonly property QtObject storage: QtObject {
            function get(key, fallback) {
                const st = (host.pluginRecord && host.pluginRecord.storage) ? host.pluginRecord.storage : null;
                if (st && st[key] !== undefined) return st[key];
                return fallback;
            }
            function set(key, value) {
                Core.dispatch("plugin.storage.set", {
                    pluginId: host.pluginId,
                    key: String(key || ""),
                    value: value
                });
            }
        }
        readonly property QtObject sounds: QtObject {
            function play(name, value) {
                Core.playSound(String(name || "buttonClick"), value !== undefined ? Number(value) : 1.0);
            }
        }
        readonly property QtObject http: QtObject {
            function request(method, url, body, opts, onDone) {
                const rid = host.pluginId + ":http:" + Date.now() + ":" + Math.floor(Math.random() * 100000);
                if (typeof onDone === "function") host._pendingHttp[rid] = onDone;
                Core.dispatch("plugin.http", {
                    reqId: rid,
                    pluginId: host.pluginId,
                    method: String(method || "GET"),
                    url: String(url || ""),
                    body: body !== undefined && body !== null ? String(body) : "",
                    headers: (opts && opts.headers) ? opts.headers : ({}),
                    timeoutSec: (opts && opts.timeoutSec) ? Number(opts.timeoutSec) : 10
                });
            }
            function get(url, opts, onDone) {
                if (typeof opts === "function") { onDone = opts; opts = ({}); }
                request("GET", url, null, opts, onDone);
            }
            function post(url, body, opts, onDone) {
                if (typeof opts === "function") { onDone = opts; opts = ({}); }
                request("POST", url, body, opts, onDone);
            }
        }
        readonly property QtObject pipewire: QtObject {
            signal meterUpdated(string subId, var data)

            function _req(action, payload, onDone) {
                const rid = host.pluginId + ":pw:" + Date.now() + ":" + Math.floor(Math.random() * 1000000);
                const body = payload || ({});
                body.reqId = rid;
                body.pluginId = host.pluginId;
                if (typeof onDone === "function") host._pendingPw[rid] = onDone;
                Core.dispatch(action, body);
            }

            function _scopedSubId(subId) {
                return host.pluginId + ":" + host.slotType + ":" + host.slotId + ":" + host._hostNonce + ":" + String(subId || "");
            }

            function listNodes(mediaClass, onDone) {
                if (typeof mediaClass === "function") { onDone = mediaClass; mediaClass = ""; }
                _req("plugin.pw.listNodes", { mediaClass: String(mediaClass || "") }, onDone);
            }

            function getNodeParams(nodeRef, onDone) {
                _req("plugin.pw.getNodeParams", { node: nodeRef }, onDone);
            }

            function setNodeParams(nodeRef, params, onDone) {
                _req("plugin.pw.setNodeParams", { node: nodeRef, params: params || ({}) }, onDone);
            }

            function setDefaultNode(nodeRef, onDone) {
                _req("plugin.pw.setDefaultNode", { node: nodeRef }, onDone);
            }

            function setMute(nodeRef, muted, onDone) {
                _req("plugin.pw.setMute", { node: nodeRef, muted: Boolean(muted) }, onDone);
            }

            function setVolume(nodeRef, volume, onDone) {
                _req("plugin.pw.setVolume", { node: nodeRef, volume: Number(volume) }, onDone);
            }

            function subscribeMeter(subId, targetNode, rateHz, onDone) {
                if (typeof rateHz === "function") { onDone = rateHz; rateHz = 30; }
                const localId = String(subId || "");
                if (localId.length === 0) return;
                const scopedId = _scopedSubId(localId);
                host._activeMeters[scopedId] = localId;
                _req("plugin.pw.subscribeMeter", {
                    subId: scopedId,
                    targetNode: targetNode,
                    rateHz: (rateHz !== undefined && rateHz !== null) ? Number(rateHz) : 30
                }, onDone);
            }

            function unsubscribeMeter(subId) {
                const localId = String(subId || "");
                if (localId.length === 0) return;
                const scopedId = _scopedSubId(localId);
                delete host._activeMeters[scopedId];
                Core.dispatch("plugin.pw.unsubscribeMeter", { subId: scopedId });
            }
        }
        readonly property var context: ({
            slotType: host.slotType,
            pluginId: host.pluginId,
            slotId: host.slotId,
            barPosition: host.barPosition,
            barHeight: host.barHeight,
            surfaceMode: host.surfaceMode,
            pillRadius: host.pillRadius,
            width: host.widgetWidth,
            height: host.widgetHeight
        })

        function setConfig(key, value, scope) {
            const k = String(key || "");
            if (k.length === 0) return;
            Core.dispatch("plugin.setConfig", {
                pluginId: host.pluginId,
                instanceId: host.effectiveInstanceId,
                key: k,
                value: value,
                scope: scope === "global" ? "global" : "instance"
            });
        }

        function refresh() {
            Core.dispatch("plugin.refresh", {
                pluginId: host.pluginId,
                slotId: host.slotId
            });
        }

        function run(args, onDone) {
            if (!args || args.length === undefined) return;
            const list = [];
            for (let i = 0; i < args.length; i++) list.push(String(args[i]));
            if (list.length > 0) {
                const payload = {
                    pluginId: host.pluginId,
                    instanceId: host.effectiveInstanceId,
                    args: list
                };
                if (typeof onDone === "function") {
                    const rid = host.pluginId + ":" + Date.now() + ":" + Math.floor(Math.random() * 100000);
                    payload.runId = rid;
                    host._pendingRuns[rid] = onDone;
                }
                Core.dispatch("plugin.run", payload);
            }
        }

        function openUrl(url) {
            const u = String(url || "");
            if (u.startsWith("https://") || u.startsWith("http://")) {
                Core.dispatch("plugin.openUrl", { url: u });
            }
        }

        function copy(text) {
            Core.dispatch("plugin.copy", { text: String(text || "") });
        }

        function notify(title, body) {
            Core.dispatch("plugin.notify", {
                title: String(title || host.meta.name || "Plugin"),
                body: String(body || "")
            });
        }

        function copyToClipboard(text) {
            Core.copyToClipboard(String(text || ""));
        }

        function openPopup() {
            if (host.popupOpenFn) host.popupOpenFn();
        }

        function closePopup() {
            if (host.popupCloseFn) host.popupCloseFn();
        }

        function showTooltip(text) {
            if (host.tooltipShowFn) host.tooltipShowFn(String(text || ""));
        }

        function hideTooltip(immediate) {
            if (host.tooltipHideFn) host.tooltipHideFn(Boolean(immediate));
        }
    }
}
