set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=a3f337270e53cd1fd2d555f08c4793f8a99a182d
cd v2
bad=""
CASE=a_fork_with_kinds_its_creator_defined
echo "== quick"
tools/ci.sh quick > q.txt 2>&1 || bad="$bad quick"
grep -E "^error|warning: unused|took" -A6 q.txt | tail -n 25 | cut -c1-300
echo "== the case, and its neighbours"
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture $CASE i9758 made_from_a_template i9726 > t.txt 2>&1 || bad="$bad case"
grep -q "test $CASE.* ok" t.txt || bad="$bad case-did-not-run"
grep -E "^test |test result|panicked|the last|served-fork|left:|right:" -A2 t.txt | cut -c1-600 | head -60
echo "== the case, five times"
for i in 1 2 3 4 5; do cargo test -p worldd --release --locked --test serve -- $CASE > t.txt 2>&1 || bad="$bad case-$i"; grep -E "test result|panicked" -A2 t.txt; done
echo "== wrong:${bad:- nothing}"
[ -z "$bad" ]
