// The Rust core, for the SwiftUI app in macos/. Implemented in crates/macos/src/lib.rs.
#pragma once

#include <stddef.h>
#include <stdint.h>

#pragma clang assume_nonnull begin

/// Strings returned by the functions below are UTF-8 and must be freed with `mt_free`.
void mt_free(char *_Nullable string);

/// Starts the download engine. Blocks until it is ready. Returns an error message, or NULL.
char *_Nullable mt_start(const char *output_dir);

/// Saves the torrent list and closes connections, for at most 3 seconds.
void mt_stop(void);

/// JSON array of search categories.
char *mt_categories(void);

/// JSON array of torrents; empty if the engine isn't running.
char *mt_downloads(void);

/// `json` is `{"ok": …}` or `{"error": "…"}`. `data` holds an image, or is empty. Both are only valid
/// during the call.
typedef void (*mt_callback)(void *context, const char *json, const uint8_t *data, size_t length);

/// Runs a request (the `Request` enum in lib.rs, as JSON) in the background. `callback` is called
/// exactly once, from any thread.
void mt_call(const char *request, void *context, mt_callback callback);

#pragma clang assume_nonnull end
