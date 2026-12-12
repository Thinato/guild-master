#!/usr/bin/env bash
# Fails if gm_sim pulls in an engine crate, directly or transitively.
set -euo pipefail
if cargo tree -p gm_sim -e normal --prefix none | grep -Eiq '^(godot|gdext|bevy|gdextension)'; then
  echo "ERROR: gm_sim depends on an engine crate:" >&2
  cargo tree -p gm_sim -e normal --prefix none | grep -Ei '^(godot|gdext|bevy|gdextension)' >&2
  exit 1
fi
echo "gm_sim is engine-free."
