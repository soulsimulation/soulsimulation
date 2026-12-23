set -uo pipefail
bad=0
base=42536df8fedeabe647219eda22cbd8ede5476b3c
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 30 origin "$GITHUB_REF" && git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
s=v2/crates/sim/src/ground/scene.rs
run() { local name=$1; shift; echo "== $name $(date +%T)"; "$@" > $RUNNER_TEMP/o 2>&1; code=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-600 | tail -${LINES_KEPT:-45}; echo "$name exit $code"; }
one() { run "$@"; [ $code = 0 ] || bad=1; }
# With the rule taken out the test must fail, for the reason named.
red() { local why=$1; shift; run "$@"; [ $code != 0 ] && grep -qF "$why" $RUNNER_TEMP/o && grep -q "test result: FAILED. 0 passed; 1 failed" $RUNNER_TEMP/o || { echo "NOT RED FOR THAT"; bad=1; }; }
floating() { (cd v2 && cargo test -p sim --lib --locked -- a_floating_body_is_counted_from_the_ground); }
LINES_KEPT=200 one format bash -c 'cd v2 && cargo fmt --all -- --check'
one floating floating
grep -q "test result: ok. 1 passed" $RUNNER_TEMP/o || { echo "the test did not run"; bad=1; }
sed -i 's/Some(Support::Surface { height, \.\. }) => height,/Some(Support::Surface { .. }) => 0,/' $s; git diff --quiet $s && { echo "nothing taken out"; bad=1; }
LINES_KEPT=25 red "1800 mm up, floating 1191000" counted-from-where-it-floats floating
git checkout -q HEAD -- $s
one sim bash -c 'cd v2 && cargo test -p sim --lib --locked -- seating:: scene:: ground::'
LINES_KEPT=40 one served bash -c 'cd v2 && cargo test -p worldd --test edit_served --locked -- put_holders:: explicit_put:: step_out:: member_bay:: member_shade:: member_beam:: member_wait:: two_bays::'
LINES_KEPT=60 one clippy bash -c 'cd v2 && cargo clippy -p sim --all-targets --locked -- -D warnings'
LINES_KEPT=25 one quick env V2_QUICK_BASE=$base bash -c 'cd v2 && bash tools/ci.sh quick'
echo "all exit $bad"
exit $bad
