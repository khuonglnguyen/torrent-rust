# Movie Torrent

An app for Ubuntu and Android, written in Rust: search for movies on The Pirate Bay (through the apibay.org API) and download the torrents right in the app, with no need for µTorrent or any other client.

## Build and run on Ubuntu

```bash
# Requires Rust (rustup). libssl-dev is not needed because the app uses rustls.
cargo build --release
./target/release/movie-torrent                 # saves to ~/Downloads/MovieTorrent
./target/release/movie-torrent /mnt/movies     # or choose another folder
```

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
| `crates/ui` | The desktop interface (`egui`); talks to the operating system through the `Platform` trait |
| `crates/desktop` | Ubuntu version: window, system fonts, choosing and opening folders, `.deb` packaging |
| `crates/android`, `android/` | Android version: bridge from Rust to Kotlin, and the Gradle project with the Jetpack Compose interface |

Packaging: `cargo deb -p movie-torrent`. Running tests: `cargo test --workspace`.

For how to build the Android version and how it works, see [docs/android.md](docs/android.md).

## Notes

- If your ISP blocks apibay.org, use a different DNS server (1.1.1.1) or a VPN.
- Only download content you have the right to download; copyright law varies by country.
