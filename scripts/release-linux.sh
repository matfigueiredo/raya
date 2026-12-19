#!/bin/sh
# Builds the signed Linux release (AppImage, .deb, .rpm) inside a Linux machine or WSL, and
# writes linux.json: the Linux entries for the update feed. release.ps1 runs this through WSL
# and merges linux.json into latest.json.
#
# Usage: scripts/release-linux.sh <source dir> <output dir> <signing key file> <base url>
#   source dir   the repository (on WSL, /mnt/c/... is fine: it is copied to a Linux folder first)
#   output dir   where the packages and linux.json go
#   key file     the updater signing key (never commit it)
set -eu
src="$1"
out="$2"
key="$3"
base="$4"

# Build on the Linux disk: much faster than /mnt/c, and node_modules must be Linux's own.
work="$HOME/raya-build"
mkdir -p "$work"
rsync -a --delete --exclude target --exclude node_modules --exclude .git "$src/" "$work/"
cd "$work/apps/desktop"
npm ci --no-audit --no-fund
export PATH="$HOME/.cargo/bin:$PATH"
TAURI_SIGNING_PRIVATE_KEY="$(cat "$key")"
export TAURI_SIGNING_PRIVATE_KEY
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD=""
npx tauri build

version="$(sed -n 's/^ *"version": *"\([^"]*\)".*/\1/p' src-tauri/tauri.conf.json | head -n 1)"
bundle="$work/target/release/bundle"
appimage="Raya_${version}_amd64.AppImage"
deb="Raya_${version}_amd64.deb"
rpm="Raya-${version}-1.x86_64.rpm"
mkdir -p "$out"
cp "$bundle/appimage/$appimage" "$bundle/deb/$deb" "$bundle/rpm/$rpm" "$out/"

sig() { tr -d '\n' < "$1.sig"; }
cat > "$out/linux.json" <<EOF
{
  "linux-x86_64": { "signature": "$(sig "$bundle/appimage/$appimage")", "url": "$base/$appimage" },
  "linux-x86_64-appimage": { "signature": "$(sig "$bundle/appimage/$appimage")", "url": "$base/$appimage" },
  "linux-x86_64-deb": { "signature": "$(sig "$bundle/deb/$deb")", "url": "$base/$deb" },
  "linux-x86_64-rpm": { "signature": "$(sig "$bundle/rpm/$rpm")", "url": "$base/$rpm" }
}
EOF
echo "Linux release files in $out:"
ls -1 "$out"
