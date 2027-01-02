# Movie Torrent

An app for Ubuntu, macOS and Android, written in Rust: search for movies on The Pirate Bay (through the apibay.org API) and download the torrents right in the app, with no need for µTorrent or any other client.

## Build and run on Ubuntu

```bash
# Requires Rust (rustup). libssl-dev is not needed because the app uses rustls.
cargo build --release
./target/release/movie-torrent                 # saves to ~/Downloads/MovieTorrent
./target/release/movie-torrent /mnt/movies     # or choose another folder
```

## Build and run on macOS

```bash
# Requires Rust (rustup) and the Xcode Command Line Tools (xcode-select --install).
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/bundle-macos.sh                      # "Movie Torrent.app" and a .dmg in target/macos
open "target/macos/Movie Torrent.app"
```

Requires macOS 13 or later. The app runs on both Apple Silicon and Intel Macs. It is only signed ad hoc: on another Mac, macOS blocks it the first time, until you click **Open Anyway** in System Settings → Privacy & Security.

## Features

The app's interface is in Vietnamese; button and tab names below are shown as they appear, with a translation.

- Search by keyword, filter by category (movies, HD movies, 4K movies, TV shows…), browse the Top 100.
- Sort by seeders, size, upload date or name; filter by minimum number of seeders.
- Click **⬇ Tải** (Download) to start downloading, or **🧲** to copy the magnet link.
- **Đang tải** (Downloading) tab: progress bar, ↓/↑ speed, peer count, time remaining; pause, resume and remove (optionally deleting the files too).
- Android: finds new versions in this repository's GitHub releases, downloads and installs them from within the app.
- The torrent list is saved: downloads continue after you close and reopen the app.

## Structure

The project is a Cargo workspace; shared code is kept separate from platform-specific code.

| Crate | Role |
|---|---|
| `crates/core` | Search (apibay.org, IMDb) and the `librqbit` download engine. No UI, not tied to any operating system |
| `crates/ui` | The `egui` interface of the Ubuntu and Android versions; talks to the operating system through the `Platform` trait |
| `crates/desktop` | Ubuntu version: window, system fonts, choosing and opening folders, `.deb` packaging |
| `crates/macos`, `macos/` | macOS version: C interface to `crates/core`, and the SwiftUI app. It doesn't use `crates/ui` |
| `crates/android`, `android/` | Android version: Rust library and Gradle project |

Packaging: `cargo deb -p movie-torrent` on Ubuntu, `scripts/bundle-macos.sh` on macOS. Running tests: `cargo test --workspace`.

For how to build the Android version and how it works, see [docs/android.md](docs/android.md).

## Notes

- If your ISP blocks apibay.org, use a different DNS server (1.1.1.1) or a VPN.
- Only download content you have the right to download; copyright law varies by country.
