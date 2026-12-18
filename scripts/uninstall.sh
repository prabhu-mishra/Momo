#!/usr/bin/env bash
# Remove a user install of Momo. Settings, tasks and memories are kept in
# ${XDG_CONFIG_HOME:-~/.config}/momo/settings.ini unless --purge is given.
set -euo pipefail
PREFIX="${PREFIX:-$HOME/.local}"
CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"
PURGE=0
[ "${1:-}" = "--purge" ] && PURGE=1

if pgrep -x momo >/dev/null 2>&1; then
  "$PREFIX/bin/momo" --quit 2>/dev/null || pkill -x momo || true
  for _ in $(seq 1 30); do pgrep -x momo >/dev/null || break; sleep 0.2; done
fi
rm -f "$PREFIX/bin/momo" \
      "$PREFIX/share/applications/momo.desktop" \
      "$PREFIX/share/applications/io.github.prabhu_mishra.Momo.desktop" \
      "$PREFIX/share/icons/hicolor/512x512/apps/momo.png" \
      "$CONFIG/autostart/momo.desktop"
rm -rf "$PREFIX/share/momo/assets"
rmdir "$PREFIX/share/momo" 2>/dev/null || true
if [ "$PURGE" = 1 ]; then
  rm -rf "$CONFIG/momo"
  echo "Momo removed, including settings."
else
  echo "Momo removed. Settings kept in $CONFIG/momo/settings.ini (use --purge to delete)."
fi
