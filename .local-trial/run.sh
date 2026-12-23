set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=7a719e5fe413e82fb7a7af06c18daffd478948a5
F='^test |test result|FAILED|panicked|^error|left:|right:|refused'
S='-- 9127 landing a_part_cut_off_half would_cut_a_soul would_shut_a_soul whose_every_landing i9568'
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | grep -vE "Compiling|Checking|Download" | tail -n 30 | cut -c1-400
echo "== sim: the guard and the last ways"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test edit_edges --test edit_classes --test edit_glide_landing --test edit_track_landing --test ordinary_geometry --test crossing_room 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" -A2 | cut -c1-500 | head -60
cargo test -p sim --release --locked --lib -- safety links routes 2>&1 | grep -E "test result|FAILED|panicked|^error" | cut -c1-600 | head
served() { cargo test -p worldd --locked --no-fail-fast --test edit_served --test landing_stranger $S 2>&1 | grep -E "$F" -A3 | cut -c1-900 | head -120; }
echo "== served, debug build, the check off"
served
echo "== served, debug build, the check on (this trial alone)"
sed -i 's/pub const WHOLE_BODY: bool = false;/pub const WHOLE_BODY: bool = true;/' crates/sim/src/links/mod.rs; git diff --stat -- crates
served
exit 0
