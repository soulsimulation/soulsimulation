set -uo pipefail
bad=0
base=fe87c6a1e00f42ade07c8cb2b28a9d7d4ed4d48c
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 30 origin "$GITHUB_REF" && git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
git fetch -q --depth 1 origin tag v0.197 || bad=1
one() { local name=$1; shift; echo "== $name"; "$@" > $RUNNER_TEMP/o 2>&1; local c=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-600 | tail -${LINES_KEPT:-80}; echo "$name exit $c"; [ $c = 0 ] || bad=1; }
one format bash -c 'cd v2 && cargo fmt -p worldd -- --check'
one switch-back bash v2/tools/ops/release/inbox-switch-back.sh
for n in 2 3; do LINES_KEPT=25 one switch-back-$n bash v2/tools/ops/release/inbox-switch-back.sh; done
LINES_KEPT=25 one quick env V2_QUICK_BASE=$base bash -c 'cd v2 && bash tools/ci.sh quick'
one the-ten-served bash -c 'cd v2 && cargo test -p worldd --locked --test words_over_restart -- --test-threads=1'
echo "all exit $bad"
exit $bad
