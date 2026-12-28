# Android version

The search and download engine is shared with desktop (`crates/core`). The interface is native: Kotlin, Jetpack Compose and Material 3 Expressive. Android-specific parts:

| Directory | Role |
|---|---|
| `crates/android` | Rust library: what the engine offers to Kotlin |
| `crates/uniffi-bindgen` | Build tool that generates the Kotlin side of `crates/android` |
| `android/` | Gradle project: interface, foreground service, certificate verification, icon |

**The move from egui is in progress.** The search screen and movie details are done. The downloads list, the About dialog and app updates don't have a screen yet; the engine functions for them already exist. Until they are done, don't publish a release from this code: users would lose those features, including the ability to update.

## Build

Requires JDK 17+, the Android SDK (platform 37.1), NDK 28.2.13676358 and Rust:

```bash
rustup target add aarch64-linux-android
cargo install cargo-ndk

export ANDROID_HOME=~/Android/Sdk      # where the Android SDK is installed
cd android
./gradlew assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Gradle calls `cargo ndk` itself, and always builds Rust with the release profile. It also generates the Kotlin code for the engine (package `app.movietorrent.engine`). By default it only builds for 64-bit phones. To add another architecture, for example for an emulator: `rustup target add x86_64-linux-android`, then `./gradlew assembleDebug -Pabis=arm64-v8a,x86_64`.

The interface's logic has unit tests: `./gradlew testDebugUnitTest`.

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
- **Bridge**: functions and types exported from `crates/android/src` with `#[uniffi::...]` become Kotlin code through [UniFFI](https://mozilla.github.io/uniffi-rs/). `suspend` functions run on the engine's own tokio runtime; cancelling them in Kotlin only discards the result.
- **Engine lifetime**: `EngineHolder` creates the engine once per process, so it survives rotation and other activity restarts.
- **Colors**: taken from the wallpaper on Android 12 and later; older versions use the fixed palettes in `ui/Theme.kt`.
- **Text in the interface** is in `res/values/strings.xml`. Error messages come from Rust.

## Common pitfalls

- **`targetSdk` is deliberately 34**: from 35, Android limits `dataSync` services to 6 hours per day.
- **`CertificateVerifier.java`** is the Java part that the `rustls-platform-verifier` crate calls into. The class name and method signatures must match that crate's version; remember to recheck them when upgrading. This implementation does not check for revoked certificates.
- **UniFFI** must be the same version in `crates/android` and `crates/uniffi-bindgen`, which the workspace `Cargo.toml` ensures.
- **The `kotlin-gradle-plugin` and Compose plugin versions** in `android/build.gradle.kts` must match.
