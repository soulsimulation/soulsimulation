set -uo pipefail
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
echo "== quick"
git fetch -q --depth 14 origin "$GITHUB_REF"
git merge-base --is-ancestor 650a7b419917cb1e5b4cedc075780393dd225612 HEAD && echo "base found"
V2_QUICK_BASE=650a7b419917cb1e5b4cedc075780393dd225612 bash tools/ci.sh quick 2>&1 | grep -vE "$q" | tail -120
echo "quick exit ${PIPESTATUS[0]}"
echo "== gatewayd inbox"
cargo test -p gatewayd --locked --lib inbox 2>&1 | grep -vE "$q" | cut -c1-400 | tail -150
echo "gatewayd exit ${PIPESTATUS[0]}"
echo "== subscription"
cargo test -p worldd --locked --lib subscription 2>&1 | grep -vE "$q" | cut -c1-400 | tail -80
echo "subscription exit ${PIPESTATUS[0]}"
echo "== served"
cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture 2>&1 | grep -vE "$q" | cut -c1-400 | tail -400
echo "served exit ${PIPESTATUS[0]}"
echo "== served again"
cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture 2>&1 | grep -vE "$q" | cut -c1-400 | tail -400
echo "served again exit ${PIPESTATUS[0]}"
exit 0
