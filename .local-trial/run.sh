set -uo pipefail
bad=0
base=d6bf0d6142611200934a7e60213a0a03299af756
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 30 origin "$GITHUB_REF" && git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
hub=v2/crates/worldd/src/views/subscription.rs; gw=v2/crates/gatewayd/src/inbox_runtime.rs
run() { local name=$1; shift; echo "== $name"; "$@" > $RUNNER_TEMP/o 2>&1; code=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-500 | tail -${LINES_KEPT:-45}; echo "$name exit $code"; }
one() { run "$@"; [ $code = 0 ] || bad=1; }
# With a rule taken out its test must fail, and by a failed test, not a build that breaks.
red() { run "$@"; [ $code != 0 ] && grep -q "test result: FAILED" $RUNNER_TEMP/o || { echo "NOT RED"; bad=1; }; }
one format bash -c 'cd v2 && cargo fmt -p worldd -p gatewayd -- --check'
one hub bash -c 'cd v2 && cargo test -p worldd --lib --locked views::'
one gateway bash -c 'cd v2 && cargo test -p gatewayd --lib --locked i9515'
one gateway-three-times bash -c 'cd v2 && for i in 1 2 3; do cargo test -p gatewayd --lib --locked i9515_a_capture_let_go_before || exit 1; done'
sed -i 's/if !b.whole \&\& !std::mem::replace(&mut b.told, true)/if false/' $hub; git diff --quiet $hub && { echo "nothing taken out"; bad=1; }
red hub-without-the-word bash -c 'cd v2 && cargo test -p worldd --lib --locked i9515'
red gateway-with-a-world-that-does-not-say-it bash -c 'cd v2 && cargo test -p gatewayd --lib --locked i9515_a'
git checkout -q $hub
sed -i 's/Some(Again::Lost) => self.gap(grant),/Some(Again::Lost) => {}/' $gw; git diff --quiet $gw && { echo "nothing taken out"; bad=1; }
red gateway-that-does-not-keep-it bash -c 'cd v2 && cargo test -p gatewayd --lib --locked i9515_a'
git checkout -q $gw
one gateway-whole bash -c 'cd v2 && cargo test -p gatewayd --locked'
one worldd-kept-words bash -c 'cd v2 && cargo test -p worldd --test words_over_restart --test own_entries_view --test offers_view --locked'
LINES_KEPT=25 one quick env V2_QUICK_BASE=$base bash -c 'cd v2 && bash tools/ci.sh quick'
echo "all exit $bad"
exit $bad
