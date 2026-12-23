set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=332a23455f75a6c3a01db8db6f6aed5e74d59b70
F='^test |test result|FAILED|panicked|^error|left:|right:|refused|^warning: unused'
cd v2
echo "== quick"
bash tools/ci.sh quick 2>&1 | grep -vE "Compiling|Checking|Download" | tail -n 60 | cut -c1-400
echo "== sim: the guard and the last ways"
cargo test -p sim --release --locked --no-fail-fast --test last_way --test edit_edges --test edit_classes --test edit_glide_landing --test edit_track_landing --test ordinary_geometry --test g3b --test crossing_room 2>&1 | grep -E "$F" -A2 | cut -c1-700 | head -150
cargo test -p sim --release --locked --lib -- safety links routes 2>&1 | grep -E "test result|FAILED|panicked|^error|left:|right:" | cut -c1-600 | head -40
echo "== without the guard's rule"
sed -i 's/^        a.shut_newly_kept(&b);/        let _ = \&mut a;/' crates/sim/src/edit/safety/mod.rs; git diff --stat -- crates
cargo test -p sim --release --locked --no-fail-fast --test last_way 2>&1 | grep -E "$F" -A2 | cut -c1-500 | grep -v "\.\.\. ok" | head -30
git checkout -q -- crates
echo "== served, the check off"
cargo test -p worldd --release --locked --no-fail-fast --test edit_served --test buildsafe_rise --test check_only --test creator_pose_guard --test landing_stranger -- 9127 buildsafe g1e would bury cut flight 2>&1 | grep -E "$F" -A3 | cut -c1-900 | head -120
echo "== served, the check on (this trial alone)"
sed -i 's/pub const WHOLE_BODY: bool = false;/pub const WHOLE_BODY: bool = true;/' crates/sim/src/links/mod.rs; git diff --stat -- crates
cargo test -p worldd --release --locked --no-fail-fast --test edit_served --test buildsafe_rise --test check_only --test creator_pose_guard --test landing_stranger -- 9127 buildsafe g1e would bury cut flight stair 2>&1 | grep -E "$F" -A3 | cut -c1-900 | head -160
exit 0
