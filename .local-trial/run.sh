set -uo pipefail
bad=0
base=eadeaf1387c2779681ac0319ed6b21418c30f591
last=5273d9e3dad3f52667ef3ba0e2769a3de75eda2a
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 30 origin "$GITHUB_REF" && git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
git fetch -q --depth 1 origin tag v0.197 || bad=1
one() { local name=$1; shift; echo "== $name"; local from=$SECONDS; "$@" > $RUNNER_TEMP/o 2>&1; local c=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-600 | tail -${LINES_KEPT:-60}; echo "$name exit $c, $((SECONDS - from)) s"; [ $c = 0 ] || bad=1; }
one format bash -c 'cd v2 && cargo fmt -p worldd -- --check'
out=.local/inbox-switch-back
one switch-back bash v2/tools/ops/release/inbox-switch-back.sh
sha256sum $out/gatewayd-*; cp $out/gatewayd-$last $RUNNER_TEMP/old
rm $out/gatewayd-$last
one switch-back-again bash v2/tools/ops/release/inbox-switch-back.sh
echo "== the older gateway, built beside a build folder in use"; cmp $out/gatewayd-$last $RUNNER_TEMP/old && echo "the same program" || { echo "another program"; bad=1; }
echo "== for comparison: the older source built in this build's own folder"
mkdir -p $RUNNER_TEMP/s && git archive $last | tar -x -C $RUNNER_TEMP/s
(cd $RUNNER_TEMP/s/v2 && CARGO_TARGET_DIR=$GITHUB_WORKSPACE/v2/target cargo build -p gatewayd --bin gatewayd --locked 2>&1 | grep -cE '^\s*Compiling (gatewayd|replica|gateway-link) ')
cmp -s v2/target/debug/gatewayd $out/gatewayd-this && echo "it is this build's gateway" || echo "it is not this build's gateway"
LINES_KEPT=25 one quick env V2_QUICK_BASE=$base bash -c 'cd v2 && bash tools/ci.sh quick'
echo "all exit $bad"
exit $bad
