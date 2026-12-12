#!/usr/bin/env bash
# Build the bridge and run the Godot project headless: bridge smoke test, then a full
# expedition played through the planner and dungeon scripts.
set -euo pipefail
cd "$(dirname "$0")/.."
./scripts/build-godot.sh >/dev/null
cd godot
run() { perl -e 'alarm 300; exec @ARGV' godot --headless --path . "$@"; }
run --import >/dev/null 2>&1 || true
run -- --smoke 2>&1 | tee /tmp/gm_smoke.log | grep -E "smoke|SMOKE"
grep -q "SMOKE PASS" /tmp/gm_smoke.log
run -- --autoplay ember_mines --fast --quit-when-done 2>&1 | tee /tmp/gm_autoplay.log | grep -E "report:|ERROR"
grep -q "report: The expedition to Ember Mines" /tmp/gm_autoplay.log
run -- --menu --menu-new 2>&1 | tee /tmp/gm_menu.log | grep -E "MENU|ERROR"
grep -q "MENU OK" /tmp/gm_menu.log
if grep -q "SCRIPT ERROR" /tmp/gm_smoke.log /tmp/gm_autoplay.log /tmp/gm_menu.log; then echo "script errors found"; exit 1; fi
echo "Godot smoke tests passed."
