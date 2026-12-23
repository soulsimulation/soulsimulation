set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=02774fa92120905cb41cfcb5d73696c71b70e207
cd v2
bad=""
show() { grep -vE "^\s*(Compiling|Downloaded|Downloading) |^start-up" | grep -E "^test |test result|panicked|^error|no line|kept as|refused|mismatch|served-|the last|left:|right:|the build said|rehearsal|template-|the creator's edit" -A3 | cut -c1-900 | head -90; }
CASE=a_fork_with_kinds_its_creator_defined
echo "== quick"
tools/ci.sh quick > q.txt 2>&1 || bad="$bad quick"
grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " q.txt | tail -n 25 | cut -c1-300
echo "== the case, and its neighbours"
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture $CASE i9758 made_from_a_template i9726 > t.txt 2>&1 || bad="$bad case"
grep -q "test $CASE.* ok" t.txt || bad="$bad case-did-not-run"
show < t.txt
echo "== the case, five times"
for i in 1 2 3 4 5; do cargo test -p worldd --release --locked --test serve -- $CASE > t.txt 2>&1 || bad="$bad case-$i"; grep -E "test result|panicked" -A2 t.txt; done
echo "== without world.kinds in the copy: the case must fail"
python3 - <<'PY' || bad="$bad arm-not-made"
p='crates/supervisor/src/deploy.rs'; s=open(p).read(); a='for name in FOLDER.into_iter().chain(SUPPORT) {'
assert s.count(a)==1; open(p,'w').write(s.replace(a,'for name in FOLDER.into_iter().chain(SUPPORT).filter(|n| *n != "world.kinds") {'))
PY
cargo test -p worldd --release --locked --test serve -- --nocapture $CASE > t.txt 2>&1 && bad="$bad arm-passed"
grep -q "test $CASE.* FAILED" t.txt || bad="$bad arm-did-not-run"
show < t.txt
echo "== wrong:${bad:- nothing}"
[ -z "$bad" ]
