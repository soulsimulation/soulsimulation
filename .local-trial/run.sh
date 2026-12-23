set -uo pipefail
BASE=42536df8fe
export V2_QUICK_BASE=$BASE
HERE=$PWD/.local-trial; bad=""
part=$1
[ "$part" = scenes ] || cd v2
T="^test |test result|FAILED|left:|right:"
step() { # step <name> <lines> <pattern> <command...>
  local n=$1 k=$2 p=$3 t=$SECONDS; shift 3; echo "== $n"
  "$@" > out.txt 2>&1 || bad="$bad [$n]"
  grep -E "$p|^error|panicked" -A6 out.txt | cut -c1-900 | tail -n "$k"; echo "== $n took $((SECONDS - t)) s"
}
arm() { # arm <name> <command...>: the rule taken out, so its test must fail, and compile
  local n=$1; shift; echo "== $n: must fail"
  git diff --stat -- crates | tail -1
  if "$@" > out.txt 2>&1; then bad="$bad [$n passes]"; fi
  grep -q "test result: FAILED" out.txt || bad="$bad [$n did not run]"
  grep -E "^error|panicked|left:|right:|test result" -A1 out.txt | cut -c1-300 | head -14
  git checkout -q -- crates
}
case $part in
scenes)
git fetch -q --deepen 30 origin
mkdir -p .local/import-eden
for t in eden-2026:eden mars-two:mars; do
  node v2/tools/import-eden/export/export.ts --template "worlds/templates/${t%%:*}.json" --out ".local/import-eden/${t%%:*}.facts.json" --map "content/worlds/${t##*:}/map.json" > out.txt 2>&1 && echo "exported $t" || { bad="$bad [$t]"; tail -n 4 out.txt | cut -c1-300; }
done
;;
sim)
step "a step beside a pot" 60 "$T" cargo test -p sim --release --locked --test step_beside
sed -i 's/if near.len().max(far.len()) > 1/if near.len().max(far.len()) > 99/' crates/sim/src/links/mod.rs
arm "the rule taken out" cargo test -p sim --release --locked --no-fail-fast --test step_beside
step "the whole of sim" 60 "test result: F|FAILED|left:|right:" cargo test -p sim --release --locked --no-fail-fast
grep -c "^test result: ok" out.txt; grep "^test result: ok" out.txt | awk '{n += $4} END {print n, "passed"}'
step "the last ways and the bridges of Eden and Mars" 40 "$T" cargo test -p sim --release --locked --no-fail-fast --test last_way --test routes --test walk -- --ignored keeps_every bridges
;;
same)
python3 - <<'EOP'
p = 'crates/sim/src/links/mod.rs'
s = open(p).read()
a = 'if near.len().max(far.len()) > 1'
assert s.count(a) == 1
s = s.replace(a, 'if !OLD.load(std::sync::atomic::Ordering::SeqCst) && near.len().max(far.len()) > 1')
s += "\n/// The trial's switch.\npub static OLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);\n"
open(p, 'w').write(s)
EOP
cp "$HERE/as_before.rs" crates/sim/tests/
cargo test -p sim --release --locked --test as_before -- --ignored --nocapture > same.txt 2>&1 || bad="$bad [as before]"
grep -E "^(SAME|DIFFERS) |test result|^error|panicked" -A4 same.txt | grep -vE "^(--|running)" | cut -c1-700 | head -120
grep -q "^SAME in all: 0 differ" same.txt || echo "== some crossings differ: read them"
rm -f crates/sim/tests/as_before.rs; git checkout -q -- crates
;;
served)
for h in 0 1; do
  echo "== the whole of edit_served, half $h"; t=$SECONDS
  bash tools/ci.sh worldd-edit-$h > half$h.txt 2>&1 || bad="$bad [half $h]"
  grep -E "test result|v2: worldd-edit|^error|^test .*FAILED|panicked" -A3 half$h.txt | cut -c1-400 | head -80; echo "== took $((SECONDS - t)) s"
done
;;
pots)
git checkout -q -- crates
cp "$HERE/pots.rs" crates/sim/tests/
t=$SECONDS
cargo test -p sim --release --locked --test pots -- --ignored --nocapture > pots.txt 2>&1 || bad="$bad [the pots]"
grep -E "^(POT|POTS|POTSUM) |test result|^error|panicked" -A4 pots.txt | grep -vE "^(--|test |running)" | cut -c1-1300 | head -200; echo "== took $((SECONDS - t)) s"
rm -f crates/sim/tests/pots.rs
;;
quick)
git checkout -q -- crates
step quick 20 "$T" bash tools/ci.sh quick
;;
esac
echo "== $part wrong:${bad:- nothing}"
[ -z "$bad" ]
