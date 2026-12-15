#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/env.sh
cargo build --release --locked
app="${APP_DIR:-dist/Release}/铁湾远征 · 前线.app"
root="$app/Contents"
mkdir -p "$root/MacOS" "$root/Resources"
cp target/release/iron-harbor "$root/MacOS/IronHarbor.new"
mv "$root/MacOS/IronHarbor.new" "$root/MacOS/IronHarbor"
cp scripts/Info.plist "$root/Info.plist"
cp THIRD_PARTY_NOTICES.txt "$root/Resources/THIRD_PARTY_NOTICES.txt"
if [[ ! -f "$root/Resources/AppIcon.icns" || assets/AppIcon.png -nt "$root/Resources/AppIcon.icns" ]]; then
    icons=target/AppIcon.iconset
    mkdir -p "$icons"
    for dim in 16 32 128 256 512; do
        sips -z "$dim" "$dim" assets/AppIcon.png --out "$icons/icon_${dim}x${dim}.png" >/dev/null
        sips -z "$((dim*2))" "$((dim*2))" assets/AppIcon.png --out "$icons/icon_${dim}x${dim}@2x.png" >/dev/null
    done
    iconutil -c icns "$icons" -o "$root/Resources/AppIcon.icns"
fi
plutil -lint "$root/Info.plist"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"
printf '已构建 %s/%s\n' "$PWD" "$app"
