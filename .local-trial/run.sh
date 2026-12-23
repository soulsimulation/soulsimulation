set -uo pipefail
bad=0
base=b170108376819afe345207d961e6c8f3c0366cbd
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 30 origin "$GITHUB_REF" && git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
v=v2/crates/worldd/src/state_values.rs; a=v2/crates/worldd/src/answers.rs
run() { local name=$1; shift; echo "== $name $(date +%T)"; "$@" > $RUNNER_TEMP/o 2>&1; code=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-600 | tail -${LINES_KEPT:-45}; echo "$name exit $code"; }
one() { run "$@"; [ $code = 0 ] || bad=1; }
# With a rule taken out the test must fail, for the reason named.
red() { local why=$1; shift; run "$@"; [ $code != 0 ] && grep -qF "$why" $RUNNER_TEMP/o && grep -q "test result: FAILED. 0 passed; 1 failed" $RUNNER_TEMP/o || { echo "NOT RED FOR THAT"; bad=1; }; }
taken() { git diff --quiet "$1" && { echo "nothing taken out"; bad=1; }; }
served() { (cd v2 && cargo test -p worldd --test edit_served --locked i9928); }
LINES_KEPT=200 one format bash -c 'cd v2 && cargo fmt --all -- --check'
one replica bash -c 'cd v2 && cargo test -p replica --lib --locked i9928'
LINES_KEPT=90 one served served
sed -i 's/crate::state_values::judged(&mut e, &entries, copy.tree())?/None/' $a; taken $a
red "state.value" the-world-as-it-was served
git checkout -q $a
sed -i 's/let single = matches!(.*$/let single = false;/' $v; taken $v
red "state.value" nothing-refused served
git checkout -q $v
sed -i 's/let single = matches!(.*$/let single = true;/' $v; taken $v
red "checked: " every-set-refused served
git checkout -q $v
LINES_KEPT=60 one clippy bash -c 'cd v2 && cargo clippy -p replica -p worldd -p gatewayd --all-targets --locked -- -D warnings'
LINES_KEPT=60 one edits bash -c 'cd v2 && cargo test -p worldd --locked --test edit --test check_only --test creator_geometry --test defined_activity'
LINES_KEPT=60 one worldd-lib bash -c 'cd v2 && cargo test -p worldd --locked --lib'
LINES_KEPT=60 one gateway bash -c 'cd v2 && cargo test -p gatewayd --locked'
LINES_KEPT=60 one replica-whole bash -c 'cd v2 && cargo test -p replica --locked'
LINES_KEPT=80 one edit-served bash -c 'cd v2 && cargo test -p worldd --test edit_served --locked'
LINES_KEPT=25 one quick env V2_QUICK_BASE=$base bash -c 'cd v2 && bash tools/ci.sh quick'
echo "all exit $bad"
exit $bad
