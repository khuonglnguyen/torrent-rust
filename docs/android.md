# Android version

The egui interface and the download engine are shared with desktop (`crates/ui`, `crates/core`). Android-specific parts:

| Directory | Role |
|---|---|
| `crates/android` | Rust library: `android_main`, `Platform` implementation, JNI bridge |
| `android/` | Gradle project: activity, foreground service, certificate verification, icon |

## Build

Requires JDK 17+, the Android SDK (platform 36), NDK 28.2.13676358 and Rust:

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk

export ANDROID_HOME=~/Android/Sdk      # where the Android SDK is installed
cd android
./gradlew assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Gradle calls `cargo ndk` itself, and always builds Rust with the release profile. By default it only builds for 64-bit phones. To add another architecture, for example for an emulator: `rustup target add x86_64-linux-android`, then `./gradlew assembleDebug -Pabis=arm64-v8a,x86_64`.

Debug APKs are signed with each machine's own debug key, so APKs built on two different machines can't be installed over each other. To publish the app, you need to configure your own signing key.

The app version comes from `Cargo.toml` in the root directory.

## How it works

- **Where movies are saved**: `Download/MovieTorrent` on Android 11 and later; older versions use the app's own directory (`Android/data/app.movietorrent/files/Movies`).
- **Running in the background**: while a torrent is downloading, `DownloadService` keeps the app alive and shows progress. The service stops itself when downloads finish. Swiping the app away from the recent apps list quits it completely; downloads continue when it is reopened.
- **Text input**: goes through an Android dialog, because winit ignores text from the `GameActivity` soft keyboard.
- **Scrolling**: `crates/ui/src/scroll.rs` coasts along the `OverScroller` curve, about 60% further (adjust with `FRICTION_SCALE`), replacing egui's built-in momentum. New vertical scroll areas should use `scroll::show`.
- **Font size**: follows Android's font size setting, and changes apply immediately. The sizes are in the "cỡ chữ" (font size) section of `crates/ui/src/theme.rs`; each role has one size for desktop and one (in sp) for Android. For new text, pick an existing role instead of hard-coding a number; dimensions that contain text must be computed from the line height.
- **Layout**: when the screen's short side is under 600 dp (multiplied by the font scale), `crates/ui/src/app/compact.rs` is used; tablets use the same layout as desktop.

## Common pitfalls

- **`targetSdk` is deliberately 34**: from 35, Android limits `dataSync` services to 6 hours per day.
- **Activity recreation**: winit can only create one event loop per process. When the system forces the activity to be recreated, `RestartActivity` reopens the app in a new process.
- **`CertificateVerifier.java`** is the Java part that the `rustls-platform-verifier` crate calls into. The class name and method signatures must match that crate's version; remember to recheck them when upgrading. This implementation does not check for revoked certificates.
- **`games-activity`** must be the exact version supported by the `android-activity` crate.
