set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=73ef18d69da479636083d7a5d1e950ea45cc2404
mkdir -p .local/import-eden
node v2/tools/import-eden/export/export.ts > /dev/null && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out .local/import-eden/mars-two.facts.json > /dev/null
cd v2
bad=""
step() { # step <name> <lines> <command...>: what matters of its output, and its name kept when it fails
  local n=$1 k=$2; shift 2; echo "== $n"
  "$@" > out.txt 2>&1 || bad="$bad [$n]"
  grep -E "^test |test result|FAILED|panicked|^error|left:|right:|^COUNT|^OWN|link-through-own|took" -A2 out.txt | cut -c1-600 | tail -n "$k"
}
step quick 30 bash tools/ci.sh quick
step "sim: racks, last ways, edits" 90 cargo test -p sim --release --locked --no-fail-fast --test rack_crossings --test last_way --test about_crossings --test deck_floor --test edit_edges --test edit_track_landing --test ordinary_geometry
step "sim units" 12 cargo test -p sim --release --locked --lib -- links safety routes
step "the list a world writes" 12 cargo test -p worldd --release --locked --bin worldd kept_ways
grep -q "kept_ways.* ok" out.txt || bad="$bad [list not run]"
step "served, the check off" 12 cargo test -p worldd --release --locked --test edit_served 9127
cp ../.local-trial/own9127.rs crates/sim/tests/
step "both templates" 120 cargo test -p sim --release --locked --test own9127 -- --ignored --nocapture
rm crates/sim/tests/own9127.rs
sed -i 's/pub const WHOLE_BODY: bool = false;/pub const WHOLE_BODY: bool = true;/' crates/sim/src/links/mod.rs; git diff --stat -- crates
step "served, the check on (this trial alone)" 12 cargo test -p worldd --release --locked --test edit_served 9127
echo "== wrong:${bad:- nothing}"
[ -z "$bad" ]
