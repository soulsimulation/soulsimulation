set -uo pipefail
run() { cargo test -p worldd --locked --test edit_served -- marked_things_probe --nocapture 2>&1 | grep -aE "^PROBE|panicked|left:|right:|test result|^error|^ +-->" | cut -c1-600 | head -90; }
cd v2; echo "== format"; echo "== WITH 10369"; run
git fetch -q --depth 1 origin 52f43b800e || git fetch -q --depth 50 origin main
git checkout -q 52f43b800e -- crates/sim/src crates/worldd/src || { git log -1 --format=%h origin/main; git checkout -q FETCH_HEAD -- crates/sim/src crates/worldd/src; }
git diff --cached --stat | tail -4
echo "== MAIN"; run
exit 0
