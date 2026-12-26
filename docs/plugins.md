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
- Styling & layout: `api.theme` (live `Theme` tokens — avoid hardcoded hex colors), `api.context` (`slotType`, `barPosition`, `barHeight`, `surfaceMode`, `pillRadius`, `width`, `height`)
- Actions: `api.refresh()`, `api.run(args)`, `api.notify(title, body)`, `api.copyToClipboard(text)`
- Popover (bar slots): `api.popupOpen`, `api.openPopup()`, `api.closePopup()`
- Tooltips (bar slots): `api.showTooltip(text)`, `api.hideTooltip(immediate?)` (rendered via `expd`'s floating M3E tooltip overlay)
- IPC signal: `api.ipcCalled(name, args)`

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
