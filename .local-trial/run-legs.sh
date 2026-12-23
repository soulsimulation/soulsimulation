set -uo pipefail
export V2_FULL=1; rc=0
bash v2/tools/ci.sh quick || rc=1
for l in facts-sim-0 facts-sim-1 facts-tools; do echo "== leg $l"; bash v2/tools/ci.sh $l || { echo "== LEG $l FAILED"; rc=1; }; done
exit $rc
