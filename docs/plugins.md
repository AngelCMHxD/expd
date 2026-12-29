# expd Plugin System Guide (v1.1)

Plugins live under `~/.config/expd/plugins/<id>/` (respecting `$XDG_CONFIG_HOME`). Every plugin needs a `manifest.json` whose `id` matches the folder name.

## Directory layout

```text
~/.config/expd/plugins/my-plugin/
├── manifest.json
├── bar/
│   ├── Pill.qml          # optional custom bar item
│   └── Popup.qml         # optional anchored popover (opened on pill click)
├── widgets/
│   └── Card.qml          # optional custom desktop widget
└── scripts/
    └── fetch.sh          # optional helper script
```

## Minimal `manifest.json`

```json
{
  "id": "my-plugin",
  "name": "My Plugin",
  "version": "1.0.0",
  "icon": "weather-clear",
  "apiVersion": 1,
  "slots": {
    "bar": [
      {
        "id": "status",
        "name": "Status",
        "entry": "bar/Pill.qml",
        "popupEntry": "bar/Popup.qml",
        "template": "pill",
        "defaultSection": "right",
        "onClick": ["scripts/open.sh"]
      }
    ],
    "widgets": [
      {
        "id": "card",
        "name": "My Card",
        "template": "card",
        "width": 244,
        "height": 136
      }
    ]
  },
  "dataSource": {
    "command": ["scripts/fetch.sh"],
    "mode": "oneshot",
    "intervalSec": 60,
    "timeoutSec": 10
  },
  "ipc": [
    { "name": "refresh", "description": "Emit refresh event to QML" },
    { "name": "ping", "command": ["echo", "pong"] }
  ],
  "configSchema": {
    "label": { "type": "string", "default": "Hello", "label": "Label" }
  }
}
```

- `dataSource.mode` supports `"oneshot"` (default, minimum `5`s floor, exponential failure backoff up to `300`s) and `"stream"` (reads newline-delimited JSON objects from stdout).
- Config references slots as `"plugin:<pluginId>:<slotId>"`.
- All relative paths (`entry`, `popupEntry`, `icon`, relative `command[0]`) must stay inside the plugin directory.

## Environment variables

Every `dataSource`, `onClick`, and `ipc` subprocess receives:

- `EXPD_PLUGIN_ID`
- `EXPD_PLUGIN_DIR`
- `EXPD_PLUGIN_CACHE_DIR` (`$XDG_CACHE_HOME/expd/plugins/<id>/`)
- `EXPD_PLUGIN_DATA_DIR` (`$XDG_DATA_HOME/expd/plugins/<id>/`)
- `EXPD_PLUGIN_INSTANCE_ID` (when scoped to a mounted instance)

## `PluginApi` (injected as `required property var api`)

- Metadata & state: `api.id`, `api.slotId`, `api.instanceId`, `api.meta`, `api.data`, `api.error`, `api.cacheDir`, `api.dataDir`
- Config: `api.config` (merged schema defaults → `[plugins.settings.<id>]` → `[plugins.instances.<instanceId>]`), `api.setConfig(key, value, "instance" | "global")`
- Persistence: `api.storage.get(key, fallback)`, `api.storage.set(key, value)` (stored in `$XDG_DATA_HOME/expd/plugins/<id>/storage.json`)
- Styling & layout: `api.theme` (live `Theme` tokens — avoid hardcoded hex colors), `api.context` (`slotType`, `barPosition`, `barHeight`, `surfaceMode`, `pillRadius`, `width`, `height`)
- Actions: `api.refresh()`, `api.run(args, onDone?)`, `api.http.get/post/request(...)`, `api.notify(title, body)`, `api.copyToClipboard(text)`
- Popover (bar slots): `api.popupOpen`, `api.openPopup()`, `api.closePopup()`
- Tooltips (bar slots): `api.showTooltip(text)`, `api.hideTooltip(immediate?)` (rendered via `expd`'s floating M3E tooltip overlay)
- IPC signal: `api.ipcCalled(name, args)`
- PipeWire (`api.pipewire`): native in-process PipeWire bridge available in all slots (`bar`, `widgets`, `qsTiles`, `settings`):
  - `api.pipewire.listNodes(mediaClass?, onDone)` — lists audio nodes (`id`, `name`, `description`, `mediaClass`, `channels`, `isDefault`, `isFilterChain`, `muted`, `volume`). `mediaClass` may be omitted/empty or filter by e.g. `"Audio/Source"`, `"Audio/Sink"`, `"Stream/Input/Audio"`, `"Stream/Output/Audio"`.
  - `api.pipewire.getNodeParams(nodeRef, onDone)` — reads `SPA_PARAM_Props` (`id`, `name`, `muted`, `volume`, `params`) by numeric `nodeId` or `node.name` string (also accepts `"@DEFAULT_AUDIO_SOURCE@"` / `"@DEFAULT_AUDIO_SINK@"`).
  - `api.pipewire.setNodeParams(nodeRef, paramsObj, onDone?)` — atomically writes `SPA_PROP_params` pairs (e.g. `{ "gate:gt": 0.007943, "gate:enabled": 1 }`) directly to a PipeWire node (for `module-filter-chain`, target the capture/input node).
  - `api.pipewire.setDefaultNode(nodeRef, onDone?)` — updates WirePlumber default metadata (`default.configured.audio.source` / `.sink`).
  - `api.pipewire.setMute(nodeRef, muted, onDone?)` and `api.pipewire.setVolume(nodeRef, volume, onDone?)` — live mute/volume control.
  - `api.pipewire.subscribeMeter(subId, targetNode, rateHz?, onDone?)` / `api.pipewire.unsubscribeMeter(subId)` — attaches a passive (`node.passive = true`) VU meter stream emitting `api.pipewire.meterUpdated(subId, { peakDb, rmsDb, clipping })` throttled to `rateHz` (default `30`). All subscriptions opened by a `PluginHost` are automatically unsubscribed on `Component.onDestruction` (0% CPU at rest).

## Slots & Capabilities

In addition to `slots.bar` and `slots.widgets`, manifests may declare:
- `slots.settings`: relative path to a QML file rendered as a dedicated tab in Settings (and reachable via the plugin card's **Settings** button). Lazily mounted only while open.
- `slots.qsTiles`: array of Quick Settings tiles (`id`, `name`, `style`: `"toggle"` | `"menu"`, `icon`, `menuEntry`, `onToggle`). Menu tiles open their `menuEntry` inline inside Quick Settings with full `PluginApi`.
- `capabilities`: optional informational string array (e.g. `["pipewire"]`) displayed as badges in Settings → Plugins.

## CLI commands

```bash
expd plugin list
expd plugin validate <path>
expd plugin enable <id>
expd plugin disable <id>
expd plugin reload [<id>]
expd plugin refresh <id> [<slotId>]
expd plugin call <id> <cmd> [args...]
```

## Security note

QML plugins execute in-process inside `expd`'s Qt/QML engine. `PluginApi` is an API stability contract, not a security sandbox — only install plugins you trust.
