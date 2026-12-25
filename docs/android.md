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

For an APK to publish, use `./gradlew assembleRelease`; the result is `app/build/outputs/apk/release/torrent-android-<version>.apk`.

Both builds are signed with the machine's own debug key (`~/.android/debug.keystore`), so APKs built on two different machines can't be installed over each other.

The app version comes from `Cargo.toml` in the root directory.

## Publishing an update

The app looks for updates in this repository's [GitHub releases](https://github.com/khuonglnguyen/torrent-rust/releases). To publish one:

1. Increase `version` in the root `Cargo.toml` and build the APK with `./gradlew assembleRelease`.
2. Create a release whose tag is exactly that version, for example `v0.1.4`, and attach the APK (only one `.apk` file per release).

Things to watch for:

- **Same signing key**: Android refuses to install an update signed with a different key than the installed app. Always build releases with the same `~/.android/debug.keystore`, and keep a backup of it: without that file, no further updates can be published.
- **The tag must match the version in `Cargo.toml`**: with a higher tag, the app keeps offering the same update after installing it.
- Drafts, pre-releases and tags not in `x.y.z` form (such as `v0.1.4-beta`) are ignored. The release description is shown in the update dialog.

## How it works

- **Where movies are saved**: `Download/MovieTorrent` on Android 11 and later; older versions use the app's own directory (`Android/data/app.movietorrent/files/Movies`).
- **Running in the background**: while a torrent is downloading, `DownloadService` keeps the app alive and shows progress. The service stops itself when downloads finish. Swiping the app away from the recent apps list quits it completely; downloads continue when it is reopened.
- **App updates**: checked at startup and from the "Giới thiệu" (About) dialog (`crates/core/src/update.rs`). The APK is downloaded to the app's private storage and handed to the system installer through a `FileProvider`. The first time, Android asks the user to allow installing apps from Movie Torrent.
- **Text input**: goes through an Android dialog, because winit ignores text from the `GameActivity` soft keyboard.
- **Scrolling**: `crates/ui/src/scroll.rs` coasts along the `OverScroller` curve, about 60% further (adjust with `FRICTION_SCALE`), replacing egui's built-in momentum. New vertical scroll areas should use `scroll::show`.
- **Font size**: follows Android's font size setting, and changes apply immediately. The sizes are in the "font sizes" section of `crates/ui/src/theme.rs`; each role has one size for desktop and one (in sp) for Android. For new text, pick an existing role instead of hard-coding a number; dimensions that contain text must be computed from the line height.
- **Layout**: when the screen's short side is under 600 dp (multiplied by the font scale), `crates/ui/src/app/compact.rs` is used; tablets use the same layout as desktop.

## Common pitfalls

- **`targetSdk` is deliberately 34**: from 35, Android limits `dataSync` services to 6 hours per day.
- **Activity recreation**: winit can only create one event loop per process. When the system forces the activity to be recreated, `RestartActivity` reopens the app in a new process.
- **`CertificateVerifier.java`** is the Java part that the `rustls-platform-verifier` crate calls into. The class name and method signatures must match that crate's version; remember to recheck them when upgrading. This implementation does not check for revoked certificates.
- **`games-activity`** must be the exact version supported by the `android-activity` crate.
