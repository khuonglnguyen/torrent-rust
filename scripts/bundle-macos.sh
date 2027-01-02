#!/bin/bash
# Builds "Movie Torrent.app" and a .dmg for both Apple Silicon and Intel Macs, into target/macos.
set -euo pipefail
cd "$(dirname "$0")/.."

export MACOSX_DEPLOYMENT_TARGET=13.0 # same as LSMinimumSystemVersion in macos/Info.plist
target="${CARGO_TARGET_DIR:-target}"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out="$target/macos"
app="$out/Movie Torrent.app"
dmg="$out/movie-torrent-macos-$version.dmg"

cargo build --release --locked -p movie-torrent-macos --target aarch64-apple-darwin --target x86_64-apple-darwin

rm -rf "$out"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

# One executable per architecture, built at the same time and then joined into a universal one.
build_app() { # <Rust architecture> <Swift architecture>
    swiftc -O -whole-module-optimization -parse-as-library -module-name MovieTorrent \
        -target "$2-apple-macosx$MACOSX_DEPLOYMENT_TARGET" \
        -I crates/macos/include macos/Sources/*.swift \
        "$target/$1-apple-darwin/release/libmovie_torrent_macos.a" \
        -framework Security -framework SystemConfiguration -framework CoreFoundation \
        -Xlinker -dead_strip -o "$out/movie-torrent-$2"
}
build_app aarch64 arm64 & arm=$!
build_app x86_64 x86_64 & intel=$!
wait "$arm"
wait "$intel"
lipo -create "$out/movie-torrent-arm64" "$out/movie-torrent-x86_64" -output "$app/Contents/MacOS/movie-torrent"
rm "$out/movie-torrent-arm64" "$out/movie-torrent-x86_64"
strip "$app/Contents/MacOS/movie-torrent"
cp assets/movie-torrent.icns "$app/Contents/Resources/"
cp macos/Info.plist "$app/Contents/"
plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$app/Contents/Info.plist"

# Ad-hoc signature: enough to run on this Mac. Other Macs warn about an unidentified developer.
codesign --force --sign - "$app"

staging=$(mktemp -d)
trap 'rm -rf "$staging"' EXIT
cp -R "$app" "$staging/"
ln -s /Applications "$staging/Applications"
hdiutil create -quiet -volname "Movie Torrent" -srcfolder "$staging" -format UDZO "$dmg"

echo "$app"
echo "$dmg"
