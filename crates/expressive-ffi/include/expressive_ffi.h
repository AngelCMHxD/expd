#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct EsCore EsCore;

typedef void (*EsEventCallback)(
    void *user_data,
    const char *topic_ptr,
    size_t topic_len,
    const char *json_ptr,
    size_t json_len
);

typedef struct EsImageOut {
    uint8_t *rgba_ptr;
    size_t rgba_len;
    int32_t width;
    int32_t height;
} EsImageOut;

/// Fast-path CLI IPC client (`expd toggle qs`, `stats`, `quit`, ...).
/// Returns 0 on success (writes reply into `out_buf`), non-zero on error.
int es_send_cli_ipc(const char *cmd, char *out_buf, size_t out_len);

/// Boot the Rust Tokio runtime and all `expressive-core` Linux services.
/// Pushes reactive JSON topic updates via `cb(user_data, topic, json)`.
EsCore *es_core_start(EsEventCallback cb, void *user_data);

/// Dispatch a QML action + JSON payload to the Rust backend.
void es_core_dispatch(EsCore *core, const char *action, const char *payload_json);

/// Fast-path UI sound trigger (zero JSON allocation overhead for sliders & clicks).
void es_core_play_sound(EsCore *core, const char *event, double value);

/// Fetch raw RGBA8 pixel buffer for `tray/<key>` or `notif/<id>`.
/// Returns 0 if found (caller MUST release `out->rgba_ptr` via `es_free_bytes`).
int es_core_get_image(EsCore *core, const char *key, EsImageOut *out);

/// Resolve a desktop `app_id` to an icon theme name or filesystem path.
/// Returns 0 if found.
int es_core_resolve_icon(EsCore *core, const char *app_id, char *out_buf, size_t out_len);

/// Free a byte buffer allocated by Rust (`es_core_get_image`).
void es_free_bytes(uint8_t *ptr, size_t len);

/// Capture the primary Wayland output to a PNG file via native `wlr-screencopy-unstable-v1`.
/// Returns 0 on success, non-zero on error.
int es_capture_screen_png(const char *path);
int es_capture_output_png(const char *path, const char *output_name);

/// Validate a plugin directory (`manifest.json`, IDs, paths, API version).
/// Returns 0 if valid, non-zero on error.
int es_plugin_validate(const char *path, char *out_buf, size_t out_len);

/// Callback into the host's linked libav* decoder to write a JPEG poster frame.
/// Returns 1 on success, 0 on failure.
typedef int (*EsVideoPosterFn)(const char *video_path, const char *out_path);

/// Enable or disable video wallpaper extensions in the Rust backend (matches EXPD_HAVE_FFMPEG).
void es_core_set_video_wallpapers_enabled(int enabled);

/// Register the linked libav* poster-frame extractor callback (no external `ffmpeg` CLI spawn).
void es_core_set_video_poster_fn(EsVideoPosterFn fn);

/// Cleanly shut down all background tasks and free the Rust runtime.
void es_core_stop(EsCore *core);

#ifdef __cplusplus
}
#endif
