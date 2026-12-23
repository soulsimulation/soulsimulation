set -uo pipefail
bad=0
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 1 origin tag v0.197 || bad=1
echo "== format"; (cd v2 && cargo fmt -p worldd -- --check 2>&1 | head -150; exit ${PIPESTATUS[0]}); echo "format exit $?"
echo "== switch back"; time bash v2/tools/ops/release/inbox-switch-back.sh > $RUNNER_TEMP/o 2>&1; c=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-600 | tail -80; echo "switch exit $c"; [ $c = 0 ] || bad=1
echo "== again, the old gateway already built"; time bash v2/tools/ops/release/inbox-switch-back.sh > $RUNNER_TEMP/o 2>&1; c=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-600 | tail -30; echo "again exit $c"; [ $c = 0 ] || bad=1
echo "== clippy"; (cd v2 && cargo clippy -p worldd --locked --test words_over_restart -- -D warnings 2>&1 | grep -vE "$q" | tail -60; exit ${PIPESTATUS[0]}); echo "clippy exit $?"
echo "all exit $bad"
exit $bad
