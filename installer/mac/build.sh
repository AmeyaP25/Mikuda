#!/bin/sh
# Builds Glimpse.app and target/installer/Glimpse.dmg. Runs on a Mac.
#
# Signed ad hoc, not by Apple: macOS blocks the first start, and the user
# allows it in System Settings, Privacy & Security, Open Anyway. A changed,
# unsigned app counts as a new one, so permissions may be asked again after
# an update.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)

# One program for both Apple chips and Intel.
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
# What turns speech into text, also for both.
sh installer/mac/whisper.sh

out=target/installer
app=$out/Glimpse.app
rm -rf "$app" "$out/Glimpse.dmg"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/mikuda" \
  target/aarch64-apple-darwin/release/mikuda target/x86_64-apple-darwin/release/mikuda
cp target/whisper/whisper-server "$app/Contents/MacOS/"
sed "s/@VERSION@/$version/g" installer/mac/Info.plist > "$app/Contents/Info.plist"
cp LICENSE THIRD-PARTY-NOTICES.md "$app/Contents/Resources/"

# The icon, from the Windows one.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sips -s format png assets/mikuda.ico --out "$work/icon.png" >/dev/null
mkdir "$work/Mikuda.iconset"
for size in 16 32 128 256 512; do
  sips -z $size $size "$work/icon.png" --out "$work/Mikuda.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z $double $double "$work/icon.png" --out "$work/Mikuda.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/Mikuda.iconset" -o "$app/Contents/Resources/Mikuda.icns"

# "-" is ad hoc: no Apple account. The same name each time, so macOS can
# find the permissions it gave.
codesign --force --sign - --identifier com.ferdousmikdad.mikuda.whisper "$app/Contents/MacOS/whisper-server"
codesign --force --sign - --identifier com.ferdousmikdad.mikuda "$app"
codesign --verify --deep --strict --verbose=2 "$app"

# A disk image with the app and a link to Applications, to drag it there.
mkdir "$work/disk"
cp -R "$app" "$work/disk/"
ln -s /Applications "$work/disk/Applications"
hdiutil create -volname Glimpse -srcfolder "$work/disk" -ov -format UDZO "$out/Glimpse.dmg"
hash=$(shasum -a 256 "$out/Glimpse.dmg" | cut -d ' ' -f 1)
echo "$hash  Glimpse.dmg" > "$out/Glimpse.dmg.sha256"
echo "$out/Glimpse.dmg"
echo "$(wc -c < "$out/Glimpse.dmg") bytes"
echo "$hash"
