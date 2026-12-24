set -uo pipefail
bad=0
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
b=v2/crates/worldd/src/bodies.rs; t=v2/crates/worldd/tests/edit_served/member_bay.rs
clean() { sed -E 's/Id \{ scope: Scope\(\[[^]]*\]\), counter: ([0-9]+) \}/#\1/g; s/Scope\(\[[^]]*\]\)/S/g'; }
run() { local name=$1; shift; echo "== $name $(date +%T)"; "$@" > $RUNNER_TEMP/o 2>&1; code=$?; grep -vE "$q" $RUNNER_TEMP/o | clean | cut -c1-700 | tail -${LINES_KEPT:-45}; echo "$name exit $code"; }
one() { run "$@"; [ $code = 0 ] || bad=1; }
red() { local why=$1; shift; run "$@"; [ $code != 0 ] && grep -qE "$why" $RUNNER_TEMP/o && grep -q "test result: FAILED. 0 passed; 1 failed" $RUNNER_TEMP/o || { echo "NOT RED FOR THAT"; bad=1; }; }
taken() { git diff --quiet HEAD -- "$1" && { echo "nothing taken out"; bad=1; }; }
served() { (cd v2 && timeout 900 cargo test -p worldd --test edit_served --locked -- "$@"); }
unit() { (cd v2 && cargo test -p worldd --lib --locked "$@"); }
limit=bodies::taken_tests::i8145_a_builds_members_are_left_off_their_places_after_a_try_each
LINES_KEPT=200 one format bash -c 'cd v2 && cargo fmt --all -- --check'
one bodies unit bodies::
one stations unit steps::
# The 30 s are no longer passed on: a build's two try as long as anybody.
sed -i 's/            let most = build.then_some(crate::engine::steps::LED_GIVEN_UP);/            let most = None;/' $b; taken $b
LINES_KEPT=15 red "left: \(90" limit-not-passed-on unit $limit -- --exact
git checkout -q HEAD -- $b
# They are passed on for everybody.
sed -i 's/            let most = build.then_some(crate::engine::steps::LED_GIVEN_UP);/            let most = Some(crate::engine::steps::LED_GIVEN_UP);/' $b; taken $b
LINES_KEPT=15 red "right: \(90" limit-for-everybody unit $limit -- --exact
git checkout -q HEAD -- $b
LINES_KEPT=45 one four-wide served member_bay::four_bodies_of_the_class_visitors_mostly_wear_fill_every_place --exact --ignored --nocapture
LINES_KEPT=60 one clippy bash -c 'cd v2 && cargo clippy -p worldd -p sim --all-targets --locked -- -D warnings'
echo "all exit $bad"
exit $bad
