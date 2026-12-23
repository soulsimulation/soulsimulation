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
step "the last ways and the guard" 60 "$T" cargo test -p sim --release --locked --no-fail-fast --test last_way --test edit_classes --test edit_edges
step "sim's own tests of edits, the map and set-downs" 20 "test result|FAILED|left:|right:" cargo test -p sim --release --locked --lib -- edit safety links routes setdown
step "replica's own" 20 "test result|FAILED|left:|right:" cargo test -p replica --release --locked --lib -- edit
grep -c "sides.in_way = put_in_way" crates/sim/src/edit/safety/mod.rs
sed -i 's/^        sides.in_way = put_in_way(\(.*\));$/        sides.in_way.extend(put_in_way(\1).into_iter().take(0));/' crates/sim/src/edit/safety/mod.rs
arm "nothing named" cargo test -p sim --release --locked --test last_way
grep -c "Some(\"link-no-room\") && was_open(id)" crates/sim/src/edit/safety/mod.rs
sed -i 's/Some("link-no-room") \&\& was_open(id)/Some("link-no-room") \&\& !was_open(id)/' crates/sim/src/edit/safety/mod.rs
arm "named by the ways that were shut before" cargo test -p sim --release --locked --test last_way
grep -c "s.after.kept.contains(&link)" crates/sim/src/edit/safety/mod.rs
sed -i 's/s.after.kept.contains(&link)/s.after.kept.len() > 1_000/' crates/sim/src/edit/safety/mod.rs
arm "a body on a kept way not asked" cargo test -p sim --release --locked --test last_way
;;
units)
step "worldd's findings" 40 "$T" cargo test -p worldd --locked --no-fail-fast --test part_refusal
step "worldd's own that make one" 40 "test result|FAILED|left:|right:" cargo test -p worldd --locked --no-fail-fast --lib -- buildsafe required_leave fit_return set_down
;;
on)
echo "== the check on (this trial alone)"
sed -i 's/pub const WHOLE_BODY: bool = false;/pub const WHOLE_BODY: bool = true;/' crates/sim/src/links/mod.rs; git diff --stat -- crates
step "served, the check on" 30 "$T" cargo test -p worldd --locked --test edit_served -- last_way_shut
git checkout -q -- crates
;;
off)
git checkout -q -- crates
for h in 0 1; do
  echo "== the whole of edit_served as it is, half $h"; t=$SECONDS
  bash tools/ci.sh worldd-edit-$h > half$h.txt 2>&1 || bad="$bad [edit_served, half $h]"
  grep -E "test result|v2: worldd-edit|^error|^test .*FAILED|panicked" -A3 half$h.txt | cut -c1-400 | head -80; echo "== took $((SECONDS - t)) s"
done
;;
renew)
git checkout -q -- crates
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
grep -oE "RENEW [0-9]+ us" served.txt | sort | uniq -c | sort -k3 -n | awk '{print "RENEWED", $1, "x", $3, "us"}' | tail -40; grep -c "RENEW " served.txt
grep -E "^(HEALTH|START|LIST|THINGS|REFUSED|SERVED) |test result|^error|panicked|worldd: after an edit" -A4 served.txt | grep -vE "^(--|test |running)" | cut -c1-1500 | head -400; echo "== took $((SECONDS - t)) s"
git checkout -q -- crates; rm -f crates/worldd/tests/edit_served/served_batch.rs
;;
quick)
git checkout -q -- crates
step quick 20 "$T" bash tools/ci.sh quick
;;
esac
echo "== $part wrong:${bad:- nothing}"
[ -z "$bad" ]
