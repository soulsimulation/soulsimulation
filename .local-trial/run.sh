set -uo pipefail
BASE=cb3975a840de8fbb7da8537837c35f3e8ad3d4aa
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
step "the guard and the last ways" 60 "$T" cargo test -p sim --release --locked --no-fail-fast --test last_way --test rack_crossings --test edit_classes --test edit_edges --test crossing_room
step "sim's own tests of the guard and the map" 20 "test result|FAILED|left:|right:" cargo test -p sim --release --locked --lib -- safety links routes
sed -i 's/if no_worse && now\[p as usize\] == now\[q as usize\]/if false/' crates/sim/src/routes/mod.rs
arm "the condition taken out" cargo test -p sim --release --locked --test last_way -- nothing_touched
grep -c "if no_worse && now\[p as usize\] == now\[q as usize\]" crates/sim/src/routes/mod.rs
sed -i 's/if no_worse && now\[p as usize\] == now\[q as usize\]/if no_worse/' crates/sim/src/routes/mod.rs
arm "only the first half of the condition" cargo test -p sim --release --locked --test last_way -- nothing_touched
grep -c 'now.is_some_and(|n| n != LAST_NOW)' crates/sim/src/edit/safety/mod.rs
sed -i 's/now.is_some_and(|n| n != LAST_NOW)/now.is_some_and(|n| n != "" || n == LAST_NOW)/' crates/sim/src/edit/safety/mod.rs
arm "a way as it was buries too" cargo test -p sim --release --locked --test last_way -- nothing_touched
;;
units)
step "worldd's list and the checker's town" 40 "$T" cargo test -p worldd --locked --no-fail-fast --lib -- kept_ways buildsafe
python3 - <<'PY'
p = 'crates/worldd/src/buildsafe.rs'
s = open(p).read()
a = "                self.changed = true;\n                // The ground prepared"
assert s.count(a) == 1
open(p, 'w').write(s.replace(a, "                // The ground prepared"))
PY
arm "an edit not noted" cargo test -p worldd --locked --lib -- i9127_the_list_of_kept
step "served, the check off" 20 "$T" cargo test -p worldd --locked --test edit_served -- last_way_shut
;;
on)
echo "== the check on (this trial alone)"
sed -i 's/pub const WHOLE_BODY: bool = false;/pub const WHOLE_BODY: bool = true;/' crates/sim/src/links/mod.rs; git diff --stat -- crates
step "served, the check on" 30 "$T" cargo test -p worldd --locked --test edit_served -- last_way_shut
for h in 0 1; do
  echo "== the whole of edit_served with the check on, half $h"; t=$SECONDS
  bash tools/ci.sh worldd-edit-$h > half$h.txt 2>&1 || bad="$bad [the check on, half $h]"
  grep -E "test result|v2: worldd-edit|^error|^test .*FAILED|panicked" -A3 half$h.txt | cut -c1-400 | head -80; echo "== took $((SECONDS - t)) s"
done
git checkout -q -- crates
;;
batch)
python3 - <<'PY'
def sub(p, pairs):
    s = open(p).read()
    for a, b, n in pairs:
        assert s.count(a) == n, (p, a, s.count(a))
        s = s.replace(a, b)
    open(p, 'w').write(s)
sub('crates/sim/src/walk/town.rs', [
    ('threads, crate::links::WHOLE_BODY)', 'threads, crate::links::whole_body())', 1), ('let room = crate::links::WHOLE_BODY;', 'let room = crate::links::whole_body();', 1)])
sub('crates/sim/src/routes/mod.rs', [('let room = crate::links::WHOLE_BODY;', 'let room = crate::links::whole_body();', 1)])
sub('crates/sim/src/links/mod.rs', [
    ('open, radius, WHOLE_BODY)', 'open, radius, whole_body())', 1),
    ('pub const WHOLE_BODY: bool = false;', '''pub const WHOLE_BODY: bool = false;

/// The trial's switch.
pub fn whole_body() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("WHOLE_BODY").is_ok_and(|v| v == "1"))
}''', 1)])
sub('crates/worldd/src/answers.rs', [('''                                list.renew(own)
''', '''                                let t = std::time::Instant::now();
                                let said = list.renew(own);
                                eprintln!("RENEW {} us", t.elapsed().as_micros());
                                said
''', 1)])
sub('crates/worldd/tests/edit_served.rs', [
    ('tokio::time::timeout(Duration::from_secs(30), ws.next())\n            .await\n            .expect("an answer within 30 s")', 'tokio::time::timeout(Duration::from_secs(180), ws.next())\n            .await\n            .expect("an answer within 180 s")', 1)])
PY
[ $? = 0 ] || bad="$bad [the trial's own changes]"
cp "$HERE/served_batch.rs" crates/worldd/tests/edit_served/
printf '#[path = "edit_served/served_batch.rs"]\nmod served_batch;\n' >> crates/worldd/tests/edit_served.rs
t=$SECONDS
cargo test -p worldd --release --locked --test edit_served -- served_batch --ignored --nocapture > served.txt 2>&1 || bad="$bad [the batch, served]"
grep -oE "RENEW [0-9]+ us" served.txt | sort -k2 -n | uniq -c | awk '{print "RENEWED", $1, "x", $3, "us"}' | tail -40
grep -E "^(HEALTH|START|LIST|THINGS|REFUSED|SERVED) |test result|^error|panicked|worldd: after an edit" -A4 served.txt | grep -vE "^(--|test |running)" | cut -c1-1500 | head -400; echo "== took $((SECONDS - t)) s"
git checkout -q -- crates; rm -f crates/worldd/tests/edit_served/served_batch.rs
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
