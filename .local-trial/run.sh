set -uo pipefail
bad=0
base=315ce000dd4dec353e71f6d9ad6a2a1971298478
last=5273d9e3dad3f52667ef3ba0e2769a3de75eda2a
git fetch -q --depth 60 origin "$GITHUB_REF"
git fetch -q --depth 1 origin $last
git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
out=$RUNNER_TEMP/out
step() { local name=$1; shift; echo "== $name"; "$@" > $out 2>&1; local c=$?; grep -vE "$q" $out | cut -c1-400 | tail -300; echo "$name exit $c"; [ "$c" = 0 ] || bad=1; }
fails() { local name=$1 at=$2 n=$3; shift 3; echo "== $name, where $n must fail at: $at"; "$@" > $out 2>&1; local c=$?; grep -vE "$q" $out | cut -c1-400 | tail -60; echo "$name exit $c"; if [ "$c" = 0 ] || [ "$(grep -cF -- "$at" $out)" != "$n" ]; then echo "$name did not fail so"; bad=1; fi; }
limit() { cargo test -p worldd --locked --test full_second --no-fail-fast -- --test-threads=1 --nocapture; }
hub=crates/worldd/src/views/subscription.rs
step fmt cargo fmt --all --check
step limit limit
step views cargo test -p worldd --locked --lib views
step subscription cargo test -p worldd --locked --test subscription --test hearing --test offers_view --no-fail-fast
git show $base:v2/$hub > $hub
fails without-the-change "a tick was not read" 3 limit
git checkout -q -- crates
V2_QUICK_BASE=$base step quick bash tools/ci.sh quick
echo "== the last release, with the two tests that it can run"
git worktree add -q --detach $RUNNER_TEMP/last $last
python3 - $RUNNER_TEMP/last/v2/crates/worldd/tests/full_second.rs <<'P' || bad=1
import sys
s=open('crates/worldd/tests/full_second.rs').read()
at=s.index("/// The same after a restart:"); s=s[:at].rstrip()+"\n"
s=s.replace("use replica::encode::{Name, Value, decode, encode};","use replica::encode::{Name, Value, encode};")
open(sys.argv[1],'w').write(s)
P
export CARGO_TARGET_DIR=$PWD/target
cd $RUNNER_TEMP/last/v2
fails the-last-release "a tick was not read" 2 limit
echo "all exit $bad"
exit $bad
