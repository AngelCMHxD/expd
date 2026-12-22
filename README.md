<h1 align="center">expd</h1>

A Material 3 Expressive (Android 17 Desktop / Googlebook OS inspired) Wayland desktop shell built with **Rust**.

> This is kinda heavily vibe-coded. I'm daily driving it, but it can be rough around the edges. (mainly light theme, as that's not well tested)

## Build

```sh
cmake -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build
```

## Run & IPC

```sh
# Run daemon
./build/expd

# Run side-by-side alongside another shell
./build/expd --side-by-side

# IPC commands
./build/expd toggle qs
./build/expd toggle launcher
./build/expd toggle wallpapers
./build/expd toggle settings
./build/expd screenshot
./build/expd colorpicker
./build/expd clipboard
./build/expd emoji
./build/expd lock
./build/expd stats
./build/expd quit
```

Config lives at `~/.config/expd/config.toml`. Cache (clipboard history, bangs, emoji usage, calendar) lives at `~/.cache/expd/`.
