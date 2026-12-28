<h1 align="center">expd</h1>

A Material 3 Expressive (Android 17 Desktop / Googlebook OS inspired) Wayland desktop shell built with **Rust**.

> This is kinda heavily vibe-coded. I'm daily driving it, but it can be rough around the edges. (mainly light theme, as that's not well tested)

## Install

### Arch Linux (recommended)

**Prebuilt binary (`expd-bin`, fastest):**

```sh
curl -sLO https://raw.githubusercontent.com/AngelCMHxD/expd/main/packaging/arch/expd-bin/PKGBUILD
makepkg -si
```

You can also build the tagged release (`packaging/arch/expd/PKGBUILD`) or latest `main` (`packaging/arch/expd-git/PKGBUILD`).

### Prebuilt binaries (other distros)

Quick install script (auto-detects your distro/arch, falls back to portable AppImage):

```sh
curl -fsSL https://raw.githubusercontent.com/AngelCMHxD/expd/main/install.sh | bash
```

Or download a release tarball (`arch`, `fedora`, `ubuntu-26.04` x86_64/arm64, `debian-trixie`, `opensuse-tumbleweed`) or the portable **AppImage** manually from [GitHub Releases](https://github.com/AngelCMHxD/expd/releases).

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

- `awww`: optional low-RAM animated wallpaper backend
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
expd help
expd help plugin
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

### Shell completions

Installing via `PKGBUILD` or `cmake --install build` automatically installs Fish, Bash, and Zsh completions (including dynamic plugin ID, slot, and IPC command completion).

If you run from the build directory without `cmake --install`, make sure `expd` is on your `PATH` (Fish skips autoloading completions for commands not on `PATH`) and generate the script for your shell:

```sh
# Example: put the build binary on PATH
ln -sf "$PWD/build/expd" "$HOME/.local/bin/expd"

# Fish
mkdir -p "$HOME/.config/fish/completions"
expd completions fish > "$HOME/.config/fish/completions/expd.fish"

# Bash
mkdir -p "$HOME/.local/share/bash-completion/completions"
expd completions bash > "$HOME/.local/share/bash-completion/completions/expd"

# Zsh
mkdir -p "$HOME/.local/share/zsh/site-functions"
expd completions zsh > "$HOME/.local/share/zsh/site-functions/_expd"
```

---

Config lives at `~/.config/expd/config.toml`.

Cache (clipboard history, bangs, emoji usage, calendar) lives at `~/.cache/expd/`.
