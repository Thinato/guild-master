#!/usr/bin/env bash
# Build the gdext library and copy it where godot/guild_master.gdextension expects it.
set -euo pipefail
cd "$(dirname "$0")/.."
PROFILE="${1:-debug}"
if [ "$PROFILE" = "release" ]; then cargo build -p gm_godot --release; else cargo build -p gm_godot; fi
mkdir -p godot/bin
case "$(uname)" in
  Darwin) cp "target/$PROFILE/libgm_godot.dylib" godot/bin/ ;;
  Linux)  cp "target/$PROFILE/libgm_godot.so" godot/bin/ ;;
  *)      cp "target/$PROFILE/gm_godot.dll" godot/bin/ ;;
esac
echo "Built gm_godot ($PROFILE) into godot/bin/"
