#!/usr/bin/env bash
# Build Momo and install it for the current user (no root needed).
#
#   ./scripts/install.sh              build + install to ~/.local
#   ./scripts/install.sh --autostart  also start Momo on login
#   PREFIX=/some/where ./scripts/install.sh
set -euo pipefail

cd "$(dirname "$0")/.."
PREFIX="${PREFIX:-$HOME/.local}"
DATA="$PREFIX/share/momo"
AUTOSTART=0
for arg in "$@"; do
  case "$arg" in
    --autostart) AUTOSTART=1 ;;
    -h|--help) sed -n '2,6p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

need() { command -v "$1" >/dev/null 2>&1 || { echo "missing: $1 ($2)" >&2; exit 1; }; }
need cargo "install Rust from https://rustup.rs or 'pacman -S rust'"
need pkg-config "pacman -S pkgconf"
for lib in gtk4 gtk4-layer-shell-0; do
  pkg-config --exists "$lib" || { echo "missing library: $lib (Arch: pacman -S gtk4 gtk4-layer-shell)" >&2; exit 1; }
done
command -v pw-play >/dev/null 2>&1 || command -v paplay >/dev/null 2>&1 \
  || echo "note: neither pw-play nor paplay found; Momo will stay silent" >&2

echo "==> building (release)"
cargo build --release --locked

if pgrep -x momo >/dev/null 2>&1; then
  echo "==> asking the running Momo to say goodbye"
  "$PREFIX/bin/momo" --quit 2>/dev/null || pkill -x momo || true
  for _ in $(seq 1 30); do pgrep -x momo >/dev/null || break; sleep 0.2; done
fi

echo "==> installing to $PREFIX"
install -Dm755 target/release/momo "$PREFIX/bin/momo"
rm -rf "$DATA/assets.new"
mkdir -p "$DATA/assets.new"
cp -r assets/expressions assets/sounds "$DATA/assets.new/"
mkdir -p "$DATA/assets.new/walk"
cp -r assets/walk/frames "$DATA/assets.new/walk/"
# Optional chibi art set (any subset of its pictures).
if [ -d assets/chibi ] && ls assets/chibi/*/*.png >/dev/null 2>&1; then
  cp -r assets/chibi "$DATA/assets.new/"
  find "$DATA/assets.new/chibi" -type f ! -name '*.png' -delete
fi
# Optional extra poses (only the pictures that exist).
if ls assets/poses/*.png >/dev/null 2>&1; then
  mkdir -p "$DATA/assets.new/poses"
  cp assets/poses/*.png "$DATA/assets.new/poses/"
fi
rm -rf "$DATA/assets"
mv "$DATA/assets.new" "$DATA/assets"
install -Dm644 assets/expressions/idle.png "$PREFIX/share/icons/hicolor/512x512/apps/momo.png" 2>/dev/null || true
DESKTOP="$PREFIX/share/applications/io.github.prabhu_mishra.Momo.desktop"
rm -f "$PREFIX/share/applications/momo.desktop"  # name used before v0.2.1
install -Dm644 packaging/io.github.prabhu_mishra.Momo.desktop "$DESKTOP"
sed -i "s|^Exec=.*|Exec=$PREFIX/bin/momo|" "$DESKTOP"

if [ "$AUTOSTART" = 1 ]; then
  AUTO="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/momo.desktop"
  install -Dm644 "$DESKTOP" "$AUTO"
  echo "==> autostart enabled ($AUTO)"
fi

echo "==> done. Run: momo   (quit: momo --quit)"
case ":$PATH:" in *":$PREFIX/bin:"*) ;; *) echo "note: $PREFIX/bin is not on your PATH" ;; esac
