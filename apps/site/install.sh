#!/bin/sh
# Installs Raya on Linux:  curl -fsSL https://useraya.io/install.sh | sh
#   Debian, Ubuntu, Mint, Pop!_OS...   the .deb package (apt installs what it needs)
#   Fedora, RHEL, openSUSE...          the .rpm package
#   anything else                      the AppImage, in ~/.local/bin, with a menu entry
# RAYA_FORMAT=deb|rpm|appimage picks one by hand. Running it again updates Raya.
set -eu

base="https://useraya.io/download"
say() { printf '%s\n' "$*"; }
fail() { printf 'raya: %s\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = "Linux" ] || fail "this installer is for Linux. On Windows, get Raya at https://useraya.io"
case "$(uname -m)" in
  x86_64|amd64) ;;
  *) fail "Raya for Linux is built for x86_64 for now (this machine is $(uname -m))." ;;
esac
command -v curl >/dev/null 2>&1 || fail "curl is needed"

format="${RAYA_FORMAT:-}"
if [ -z "$format" ]; then
  if command -v apt-get >/dev/null 2>&1 && command -v dpkg >/dev/null 2>&1; then
    format=deb
  elif command -v dnf >/dev/null 2>&1 || command -v zypper >/dev/null 2>&1 || command -v yum >/dev/null 2>&1; then
    format=rpm
  else
    format=appimage
  fi
fi

sudo=""
if [ "$format" != "appimage" ] && [ "$(id -u)" -ne 0 ]; then
  command -v sudo >/dev/null 2>&1 || fail "sudo is needed to install the $format package (or run with RAYA_FORMAT=appimage)"
  sudo="sudo"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

case "$format" in
  deb)
    say "Downloading Raya (.deb)..."
    curl -fL --progress-bar -o "$tmp/raya.deb" "$base/raya_amd64.deb"
    say "Installing (your password may be asked)..."
    $sudo apt-get install -y "$tmp/raya.deb"
    ;;
  rpm)
    say "Downloading Raya (.rpm)..."
    curl -fL --progress-bar -o "$tmp/raya.rpm" "$base/raya.x86_64.rpm"
    say "Installing (your password may be asked)..."
    if command -v dnf >/dev/null 2>&1; then
      $sudo dnf install -y "$tmp/raya.rpm"
    elif command -v zypper >/dev/null 2>&1; then
      $sudo zypper --non-interactive install --allow-unsigned-rpm "$tmp/raya.rpm"
    else
      $sudo yum install -y "$tmp/raya.rpm"
    fi
    ;;
  appimage)
    bin="$HOME/.local/bin"
    apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
    icons="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/128x128/apps"
    mkdir -p "$bin" "$apps" "$icons"
    say "Downloading Raya (AppImage)..."
    curl -fL --progress-bar -o "$tmp/Raya.AppImage" "$base/Raya.AppImage"
    chmod +x "$tmp/Raya.AppImage"
    mv "$tmp/Raya.AppImage" "$bin/raya-app"
    curl -fsSL -o "$icons/raya.png" "https://useraya.io/assets/raya-128.png" || true
    # AppImages mount themselves with FUSE 2; without it, they can run unpacked instead.
    run="$bin/raya-app"
    if ! ldconfig -p 2>/dev/null | grep -q 'libfuse.so.2'; then
      run="env APPIMAGE_EXTRACT_AND_RUN=1 $bin/raya-app"
    fi
    cat > "$apps/raya.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Raya
Comment=Run several coding agents in parallel
Exec=$run
Icon=raya
Categories=Development;
Terminal=false
EOF
    say "Installed in $bin/raya-app"
    ;;
  *) fail "unknown RAYA_FORMAT: $format (use deb, rpm or appimage)" ;;
esac

say ""
say "Raya is installed. Open it from your app menu."
