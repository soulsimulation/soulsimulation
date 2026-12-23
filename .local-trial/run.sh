set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=$(git rev-parse HEAD~5)
cd v2
bad=""
step() { # step <name> <command...>: its last lines, and its name kept when it fails
  local n=$1; shift; echo "== $n"
  "$@" > out.txt 2>&1 || bad="$bad [$n]"
  grep -E "test result|FAILED|panicked|^error|left:|right:|the build said|^✖|^not ok|ℹ (pass|fail)|took" -A2 out.txt | cut -c1-600 | tail -n 40
}
step quick bash tools/ci.sh quick
step clippy cargo clippy -p sim -p supervisor -p ops -p worldd --all-targets --locked -- -D warnings
step supervisor cargo test -p supervisor --release --locked --no-fail-fast
step sim cargo test -p sim --release --locked --no-fail-fast --lib -- log checkpoint
step ops cargo test -p ops --release --locked --no-fail-fast
step served cargo test -p worldd --release --locked --no-fail-fast --test serve -- i9726 i9758 made_from_a_template a_fork_with_kinds
step release node --test tools/ops/release/release.test.mjs
echo "== the first checkpoint, as before: the copy's test must fail"
python3 - <<'PY' || bad="$bad [arm not made]"
p='crates/supervisor/src/deploy.rs'; s=open(p).read(); a='kept.iter().find(|(n, _)| *n >= from)'
assert s.count(a)==1; open(p,'w').write(s.replace(a,'kept.first()'))
PY
cargo test -p supervisor --release --locked --no-fail-fast --lib i9726_a_copy > out.txt 2>&1 && bad="$bad [arm passed]"
grep -q "i9726_a_copy.* FAILED" out.txt || bad="$bad [arm did not run]"
grep -E "test result|left:|right:" out.txt
echo "== wrong:${bad:- nothing}"
[ -z "$bad" ]
