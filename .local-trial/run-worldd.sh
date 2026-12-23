set -uo pipefail
export V2_FULL=1; rc=0
for k in ${PARTS:-0 1 2 3 4 5 6}; do echo "== part $k"; bash v2/tools/ci.sh facts-worldd-$k || { echo "== PART $k FAILED"; rc=1; }; done
exit $rc
