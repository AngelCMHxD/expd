# Expressive Shell (Quickshell + Umbriel)

A Material 3 Expressive (Android 17 Desktop / Googlebook OS inspired) Wayland desktop shell built with **Quickshell** for the **Umbriel** compositor.

> This is kinda heavily vibe-coded. I'm daily driving it, but it can be rough around the edges. (mainly light theme, as that's not well tested)

---

## Features

- Bar: Clock + Calendar shade, workspace + scratchpad indicators (with mouse-wheel scrolling on workspaces), media pill (with a visualizer behind it!! :D), background apps, keyboard layout indicator (auto-shown when multiple layouts are configured), notifications and control center (right-click the status cluster to cycle dock mode)
- Dock: Can be fixed, pop-up or disabled (auto-hides on fullscreen). Has pinned and running apps, multi-window count badges & click-to-cycle between open windows, and native drag-and-drop to pin/reorder apps or drop files onto a dock app ("Open with <App>"). You can also right-click on the launcher or bar to pin or unpin an app
- Launcher: Spotlight/Raycast-style hybrid with Grid/List view toggle (`Tab`), category filter chips, fuzzy search with highlighted matches, keyboard navigation, optional sorting by most opened apps, inline calculator (`= expr` or auto-detected math with arbitrary-precision integers), `!bangs` with autocomplete, shell command runner (`> cmd` in background or terminal), web search (`? query`), quick system commands, and dragging apps to the Dock or Desktop
- Control Center (Quick Settings): Well, it's quick settings, no need to explain much. It follows the design principle of Android 17, plus a System Monitor page (CPU, GPU, RAM, network graphs & system info), Wi-Fi Hotspot creation/management, multi-interface Ethernet view (IPv4, link speed, USB tethering), per-app audio volume/mute mixer + input/output device pickers, Caffeine (customizable awake durations), `swayidle` auto-lock/sleep settings, battery low/critical alerts, live customization of Quick Settings tiles & drag-and-drop Top Bar ordering + hiding tray icons, wallpaper auto-rotation (random/alphabetical, preset or custom interval) & Matugen color scheme selector, built-in update checker/updater + restart button, and optional systemd scope isolation for launched apps (OOM-safe)
- Night Light: Scheduled color temperature control in Quick Settings with custom time/intensity stops. Optional (prefers `wl-gammarelay-rs` for flicker-free live updates, with `gammastep` / `wlsunset` / `hyprsunset` fallback)
- Desktop Widgets: Customizable widgets on the wallpaper layer (Clock & Actions, Digital/Analog clocks, System Monitor, Media / Media Card, Calendar, Agenda, Notifications Feed, Battery & Power, Quick Toggles, Storage & RAM, Audio). Right-click any widget (or use the settings button) to open the grid-snapping edit mode
- Desktop Icons: Icons on the wallpaper layer with grid snapping, configurable icon scale (`S` / `M` / `L` / `XL`), automatic widget avoidance, rubber-band multi-select, right-click context menu, overflow popup when the grid fills up, and native Wayland drag-and-drop (drag apps from Launcher/Dock to create `.desktop` shortcuts, or drop external files onto the desktop or folders)
- Umbriel Compositor Settings GUI: Built-in visual editor for `~/.config/umbriel/config.toml` with live search (including synonyms) across 8 sections: Layout (scrolling, dwindle, master, stacking, tab groups, struts), Appearance (borders, blur, shadows, title/tab bars), Effects & Animations (shaders, elastic window drag physics), Overview & Hot Corners, Input, Keybinds (with live key-combo recorder), Displays (interactive drag-to-arrange monitor canvas with edge snapping, scale, modes, VRR, HDR), and System & Autostart commands
- Notifications: Has a `org.freedesktop.Notifications` server with per-app grouping, image previews, action rows, collapsible notifs, and an Android 17-style overflow shelf pill when notifications extend below the fold
- Screenshot & Annotation Tool: Frozen fullscreen region picker with Instant screenshot mode (`Copy` / `Save` / `Both` on release), configurable capture delay & delayed retake popup, configurable `Ctrl`/`Shift` modifiers for 1:1 square lock and drag-to-move selection, window snapping, pen, highlighter, line, arrows, rectangle, circle, text, numbered markers, eraser, color picker, eyedropper, undo/redo, and automatic clipboard copy + save. Optional.
- Screen Recording: Region video recording powered by `wf-recorder` with `MP4` / `GIF` output, selectable FPS (`5–120`), CRF quality slider (`0–51`), and system + microphone audio toggles. Optional.
- Calendar + Google Calendar: Has some colored event dots and your agenda synced via GNOME Online Accounts (`goa-daemon`). Optional.
- Lock Screen & Polkit Agent: Lock screen that also has `fprintd` fingerprint verification. A polkit dialog is also available, with fingerprint support too. Optional.
- Clipboard History: This is pretty much `cliphist` but with a pretty interface, kinda barebones. Supports image previews. Optional.
- Emoji Picker: Search and copy emojis quickly.
- Color Picker: Standalone screen color picker / eyedropper overlay.
- Dynamic Material 3 Theming: `matugen` palette extraction from your active wallpaper, and uses Noctalia-compatible app templates. Matugen is kinda coupled, so best to have it :P

---

## Dependencies

### Core (please make sure you have these :c)
```bash
sudo pacman -S quickshell matugen python python-pillow python-numpy pipewire wireplumber libpulse networkmanager bluez-utils brightnessctl zenity libnotify xdg-utils
```

### Optional (features might not be available, but overall the shell still works)
| Feature | Packages |
| --- | --- |
| Screenshots, video recording, and annotations | `grim` `wf-recorder` `wl-clipboard` |
| Clipboard history | `cliphist` `wl-clipboard` |
| Idle auto-lock and sleep | `swayidle` |
| Google Calendar support | `gnome-online-accounts` `gnome-online-accounts-gtk` |
| Animated wallpapers | `awww` |
| Power profiles tile | `power-profiles-daemon` |
| Fingerprint support | `fprintd` |
| Night Light | `wl-gammarelay-rs` (recommended, AUR) or `gammastep` / `wlsunset` / `hyprsunset` |

```bash
# Install all optional packages at once (Arch / CachyOS)
sudo pacman -S grim wf-recorder wl-clipboard cliphist swayidle gnome-online-accounts gnome-online-accounts-gtk power-profiles-daemon fprintd gammastep
```

---

## Umbriel Setup (`~/.config/umbriel/config.toml`)

### Autostart
```toml
[general]
autostart = [
  "qs",
  "wl-paste --type text --watch cliphist store",
  "wl-paste --type image --watch cliphist store",
  "python3 ~/.config/quickshell/scripts/idle-manager.py",
]
```

### Keybinds (Optional, you decide what you want or don't want)
```toml
[binds]
"Mod" = { action = "spawn qs ipc call shell toggle launcher", repeat = false }
"Mod+L" = { action = "spawn qs ipc call shell lock", repeat = false }
"Mod+V" = { action = "spawn qs ipc call shell toggle clipboard", repeat = false }
"Mod+W" = { action = "spawn qs ipc call shell toggle wallpapers", repeat = false }
"Mod+Ctrl+Shift+S" = { action = "spawn qs ipc call shell toggle quicksettings", repeat = false }
"Print" = { action = "spawn qs ipc call shell toggle screenshot", repeat = false }
"XF86PowerOff" = { action = "spawn qs ipc call shell toggle session", allow_when_locked = true, repeat = false } # if you want this keybind, make sure to disable the power key handling from logind!!! :P
```

---

## IPC

Commands follow `qs ipc call shell <command> [arg]`:

| Command | Description |
| --- | --- |
| `help` | List all available IPC commands |
| `toggle launcher` | Toggle the app launcher |
| `toggle wallpapers` | Toggle the wallpaper picker |
| `toggle clipboard` | Toggle clipboard history |
| `toggle emoji` | Toggle Emoji picker |
| `toggle screenshot` | Open screenshot & annotation overlay |
| `toggle colorpicker` | Open color picker overlay |
| `toggle record` | Toggle screen recorder |
| `toggle quicksettings` | Toggle Control Center |
| `toggle sysmon` | Toggle the System Monitor inside Control Center |
| `toggle umbriel` | Toggle Umbriel compositor settings GUI |
| `toggle notifications` | Toggle Notifications shade |
| `toggle calendar` | Toggle Calendar & agenda shade |
| `toggle keyboard` | Toggle Keyboard layout picker |
| `toggle media` | Toggle Media player card |
| `toggle session` | Toggle Power / Session overlay |
| `toggle theme` | Switch between Dark and Light mode |
| `toggle widgets` | Show/hide desktop widgets |
| `toggle icons` | Show/hide desktop icons |
| `toggle awww` | Toggle animated (`awww`) vs static wallpaper |
| `lock` | Lock the session immediately |
| `nextWallpaper` | Switch to the next wallpaper |
| `cycleDock` | Cycle dock mode (`always` → `popup` → `off`) |
| `setDock <mode>` | Set dock mode (`always`, `popup`, or `off`) |
| `restart` | Restart the shell |
| `checkUpdates` | Check for shell updates |
| `updateShell` | Update the shell |

---

## Guides

It has a GUI settings panel, you probably won't get lost there :D

---

## Config Layout

The shell source itself is split into `components/`, `services/`, `theme/`, and `scripts/`.

Everything is inside `~/.config/expressive-shell/`: 

```text
settings.json       # Preferences
colors.json         # Current Matugen palette
templates/          # User templates, any Noctalia template should work
```

## Screenshots

### Control Panel
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/562dc7f4-e80a-4b79-9be1-2ce9b0390806" />

### Music Player
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/da859b0b-3c89-4d96-9b43-5da4d24e9a51" />

### Settings
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/687fb4e2-1332-4c3f-896d-0c870abad9f4" />

### Calendar
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/354f3a25-91ae-4c3b-a6b1-5087a7f890cc" />

### Launcher
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/40d81787-5c83-45ea-8878-4ed94ef66400" />

### Wallpaper Picker
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/53cef8ea-777c-46be-8912-1fce214afbf5" />

### Notifications
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/118aca09-7452-4fcc-9de1-a81995f955e0" />

### Screenshot tool
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/3530b404-a0c8-4599-b6c8-bacc764b2d08" />



