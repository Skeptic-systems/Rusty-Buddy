#!/bin/bash
# Renders every screen in both orientations and languages with the Rust UI and compares
# them with the C++ simulator's shots in firmware/sim/shots (if present).
set -e
cd "$(dirname "$0")/.."
. ./env.sh
cargo build -q -p rb-sim
mkdir -p shots
for o in landscape portrait; do
  for lang in en de; do
    (cd shots && ../target/debug/rb-sim.exe $o-$lang $([ $o = landscape ] && echo 1 || echo 0) $lang >/dev/null)
    [ -d ../sim/shots ] && python -W ignore tools/compare.py ../sim/shots shots $o-$lang- shots/cmp | grep -v " 0 px" || true
  done
done
echo "shots in firmware/display/shots"
