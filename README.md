# Expressive Shell v2 (Rust + GTK4 + Libadwaita)

A native Material 3 Expressive Wayland desktop shell for the **Umbriel** compositor, built as a pure-Rust multi-binary Cargo workspace with zero Python/Bash super-glue scripts.

## Workspace Layout

- `crates/expressive-core` — Reusable native Linux services (`$UMBRIEL_SOCKET` async IPC, `zbus` MPRIS2, `pipewire` + `rustfft` 24-band audio visualizer, live Matugen `colors.json` watcher, typed `config.toml`).
- `crates/expressive-shell` — Resident Wayland shell daemon (`gtk4-rs` + `libadwaita` `adw::SpringAnimation` + `gtk4-layer-shell`).
- `crates/expressive-settings` — Standalone `xdg-toplevel` Settings app *(Milestone 2+)*.
- `crates/expressive-capture` — Standalone screenshot, annotation & color picker tool *(Milestone 2+)*.

## Milestone 1 PoC — Quick Test & RAM Benchmark

Build in release mode:
```bash
cargo build --release -p expressive-shell
```

### Test side-by-side without stopping Quickshell
Anchors the PoC bar to the bottom edge (`exclusive_zone = 0`) so it won't overlap your live Quickshell `TopBar`:
```bash
./target/release/expressive-shell --side-by-side
```

### Test standalone (real top edge + Umbriel blur)
```bash
pkill -x qs
./target/release/expressive-shell
```

### CLI IPC Commands
```bash
./target/release/expressive-shell toggle media
./target/release/expressive-shell toggle qs
./target/release/expressive-shell stats
./target/release/expressive-shell quit
```

### Compare GPU (`vulkan`) vs CPU (`cairo`) RAM
```bash
GSK_RENDERER=vulkan ./target/release/expressive-shell --side-by-side
GSK_RENDERER=cairo  ./target/release/expressive-shell --side-by-side
```
