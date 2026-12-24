set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^named|^test .*FAILED|test result|panicked|called|left:|right:|one in the other|Vec3 \{|reads among|lie there|choices:|clear of|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|crates/|^[+-]" | tail -120 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "choice" cargo test -p sim --locked --lib -- setdown::tests::choice --nocapture --test-threads=1
part "sim forms slots edit setdown scene" cargo test -p sim --locked --lib -- forms slots edit setdown ground::scene
part "clear place, same moment" cargo test -p worldd --locked --test edit_served -- clear_place
part "acts" cargo test -p worldd --locked --test acts
part "setdown served" cargo test -p worldd --locked --test setdown
part "resting slots" cargo test -p worldd --locked --test resting_slots --test god_kind_floors
echo "green so far: rc $rc"
git checkout -q -- crates
sed -i 's/all.len() > BOXES_MOST/false/; s/if !matches!(&rows, Value::Array(r) if r.len() > BOXES_MOST)/if true/' crates/sim/src/compare.rs; git diff --stat -- crates
part "all boxes one by one (must fail)" timeout 600 cargo test -p sim --locked --lib -- setdown::tests::choice
git checkout -q -- crates
sed -i 's/if !one(&a.round, &b.round)/if false/' crates/sim/src/compare.rs; git diff --stat -- crates
part "no box round them first (must fail)" timeout 600 cargo test -p sim --locked --lib -- setdown::tests::choice
git checkout -q -- crates
sed -i 's/Cell::new(PAIRS_MOST)/Cell::new(usize::MAX)/' crates/sim/src/compare.rs; git diff --stat -- crates
part "pairs without a most (must fail)" timeout 600 cargo test -p sim --locked --lib -- setdown::tests::choice
git checkout -q -- crates
sed -i 's/^ *\.take(most)$//' crates/sim/src/ground/scene.rs; git diff --stat -- crates
part "all places (must fail)" timeout 600 cargo test -p sim --locked --lib -- setdown::tests::choice
git checkout -q -- crates
part "optimised times" cargo test -p sim --release --locked --lib -- a_choice_of_place_compares --nocapture
part "edit_served whole" cargo test -p worldd --locked --test edit_served
echo "end rc $rc"
exit 0
