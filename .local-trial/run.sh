# The final test against main's engine.
set -uo pipefail
git fetch -q --depth 1 origin 650a7b419917cb1e5b4cedc075780393dd225612 || exit 1
git checkout -q 650a7b419917cb1e5b4cedc075780393dd225612 -- v2/crates/gatewayd v2/crates/worldd/src || exit 1
git diff --cached --stat
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
echo "== served"
cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture 2>&1 | grep -vE "$q" | cut -c1-400 | tail -400
echo "served exit ${PIPESTATUS[0]}"
exit 0
