#!/bin/bash
# Builds "Movie Torrent.app" and a .dmg for the architecture of this Mac, into target/macos.
set -euo pipefail
cd "$(dirname "$0")/.."

export MACOSX_DEPLOYMENT_TARGET=11.0 # same as LSMinimumSystemVersion in assets/Info.plist
target="${CARGO_TARGET_DIR:-target}"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out="$target/macos"
app="$out/Movie Torrent.app"
dmg="$out/movie-torrent-macos-$version-$(uname -m).dmg"

cargo build --release --locked -p movie-torrent

rm -rf "$out"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/movie-torrent" "$app/Contents/MacOS/"
cp assets/movie-torrent.icns "$app/Contents/Resources/"
cp assets/Info.plist "$app/Contents/"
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
