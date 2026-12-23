set -uo pipefail
bad=0
base=841494104d
git fetch -q --depth 40 origin "$GITHUB_REF"
base=$(git rev-parse $base) && git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
step() { local name=$1; shift; echo "== $name"; "$@" 2>&1 | grep -vE "$q" | cut -c1-400 | tail -300; local c=${PIPESTATUS[0]}; echo "$name exit $c"; [ "$c" = 0 ] || bad=1; }
V2_QUICK_BASE=$base step quick bash tools/ci.sh quick
step views cargo test -p worldd --locked --lib views
step served cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture
grep -m1 "model name" /proc/cpuinfo
step bench cargo test --release -p worldd --locked --test catch_up -- --ignored --nocapture
echo "all exit $bad"
exit $bad
