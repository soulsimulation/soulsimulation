set -uo pipefail
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 14 origin "$GITHUB_REF"
git merge-base --is-ancestor 841494104d274959887816eff588d19427562665 HEAD && echo "base found"
V2_QUICK_BASE=841494104d274959887816eff588d19427562665 bash tools/ci.sh quick 2>&1 | grep -vE "$q" | tail -120
echo "quick exit ${PIPESTATUS[0]}"
nproc; grep -m1 "model name" /proc/cpuinfo
cargo test --release -p worldd --locked --test catch_up -- --ignored --nocapture 2>&1 | grep -vE "$q" | cut -c1-300 | tail -60
echo "bench exit ${PIPESTATUS[0]}"
exit 0
