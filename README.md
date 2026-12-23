<h1 align="center">expd</h1>

A Material 3 Expressive (Android 17 Desktop / Googlebook OS inspired) Wayland desktop shell built with **Rust**.

> This is kinda heavily vibe-coded. I'm daily driving it, but it can be rough around the edges. (mainly light theme, as that's not well tested)

## Install

### Arch Linux (recommended)

```sh
curl -sLO https://raw.githubusercontent.com/AngelCMHxD/expd/main/packaging/arch/PKGBUILD
makepkg -si
```

### Build from source

```sh
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build
sudo cmake --install build
```

For a user-local install (no `sudo`):

```sh
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$HOME/.local"
cmake --build build
cmake --install build
```

### Optional dependencies

- `awww`: animated wallpaper daemon support
- `fprintd`: fingerprint unlock support
- `gnome-online-accounts` + `gnome-online-accounts-gtk`: Google Calendar sync
- `polkit`: authentication agent support
- `power-profiles-daemon` (or ppd compatible alternative): power profile switching

## Run & IPC

```sh
# Run daemon
expd

# Run side-by-side alongside another shell
expd --side-by-side

# IPC commands
expd toggle qs
expd toggle launcher
expd toggle wallpapers
expd toggle settings
expd screenshot
expd colorpicker
expd clipboard
expd emoji
expd widgets
expd widgets-edit
expd lock
expd stats
expd quit
```

Config lives at `~/.config/expd/config.toml`.

Cache (clipboard history, bangs, emoji usage, calendar) lives at `~/.cache/expd/`.
