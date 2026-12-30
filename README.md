<h1 align="center">expd</h1>

A Material 3 Expressive (Android 17 Desktop / Googlebook OS inspired) Wayland desktop shell built with **Rust**.

> This is kinda heavily vibe-coded. I'm daily driving it, but it can be rough around the edges. (mainly light theme, as that's not well tested)

## Install

### Quick install (recommended)

Auto-detects your distro and architecture (`arch`, `fedora`, `ubuntu-26.04` x86_64/arm64, `debian-trixie`, `opensuse-tumbleweed`), falls back to the self-contained **AppImage** on older/other x86_64 distros, verifies SHA-256, sets up shell completions + `PATH`, and offers to install missing runtime dependencies:

```sh
curl -fsSL https://raw.githubusercontent.com/AngelCMHxD/expd/main/install.sh | bash
```

You can also download release tarballs or the portable AppImage manually from [GitHub Releases](https://github.com/AngelCMHxD/expd/releases).

### Arch Linux (PKGBUILD)

For a `pacman`-tracked install using the prebuilt binary (`expd-bin`):

```sh
curl -sLO https://raw.githubusercontent.com/AngelCMHxD/expd/main/packaging/arch/expd-bin/PKGBUILD
makepkg -si
```

Source PKGBUILDs are also available for the tagged release (`packaging/arch/expd/PKGBUILD`) and latest `main` (`packaging/arch/expd-git/PKGBUILD`).

### Build from source

For a user-local install (recommended for development and in-app **Dev mode / Auto-compile**, since updates stay user-owned and never need root/`pkexec`):

```sh
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$HOME/.local"
cmake --build build
cmake --install build
```

Alternatively, you can build without installing and symlink `$HOME/.local/bin/expd -> "$PWD/build/expd"` (the binary automatically resolves `qml/` and helper scripts relative to the build directory).

For a system-wide install (requires `sudo` / `pkexec` to update):

```sh
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=/usr
cmake --build build
sudo cmake --install build
```

> Avoid keeping duplicate `expd` binaries in both a system directory (`/usr/local/bin/expd` or `/usr/bin/expd`) and `~/.local/bin/expd` — system directories usually appear earlier in `PATH` and will shadow local builds.

### Optional dependencies

- `awww`: optional low-RAM animated wallpaper backend
- `ffmpeg` (`libavformat`, `libavcodec`, `libswscale`, `libavutil`): optional native video wallpaper support (`-DEXPD_ENABLE_FFMPEG=OFF` to disable at build time)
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
expd toggle sysmon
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
