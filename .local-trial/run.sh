set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|test result|panicked|called|the part|left:|right:|^error|^warning|^ +-->|problem|refus|crates/" | tail -60 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "architecture" node ../tools/arch/check.mjs
part "format" cargo fmt --all --check
part "sized" cargo test -p sim --locked --lib -- setdown::tests::sized
part "sim" cargo test -p sim --locked --lib --test ordinary_tops --test ordinary_consumers
part "second_cup" cargo test -p worldd --locked --test edit_served -- --test-threads=2 second_cup clear_place
part "worldd set-downs" cargo test -p worldd --locked --test setdown
part "closed" cargo test -p worldd --locked --lib -- closed
part "Clippy" cargo clippy -p replica -p sim -p worldd --all-targets --locked -- -D warnings
M=crates/sim/src/setdown/mod.rs; cp $M /tmp/mod.rs
python3 - <<'P'
p='crates/sim/src/setdown/mod.rs'; s=open(p).read()
for a,b in [('!unseen(*id)','!unseen(*id) || true'),('!(0..=BOUNDS_MOST_MM).contains(mm)','!(0..=i64::MAX).contains(mm) && *mm > BOUNDS_MOST_MM'),('high.checked_mul(1000)?','high * 1000'),
  ('v.unsigned_abs() <= COUNTED','v.unsigned_abs() <= COUNTED || true'),('a.abs_diff(b) <= SIZED_NEAR.unsigned_abs()','(a - b).abs() <= SIZED_NEAR'),('Some(y1)) = (up(ys[0]), up(ys[1]))','Some(y1)) = (up(ys[0]), Some(x.pos.y + ys[1]))'),('i128::from(a) - i128::from(b)','i128::from(a - b)'),
  ('                Err(_) => false,\n            };\n            r.detail','                Err(_) => true,\n            };\n            r.detail')]:
    assert s.count(a)==1,a; s=s.replace(a,b)
open(p,'w').write(s)
P
[ $? = 0 ] || rc=1
echo "== red"; cargo test -p sim --locked --lib -- setdown::tests::sized 2>&1 | grep -aE "^test |test result|panicked|called|^error" | cut -c1-300
cp /tmp/mod.rs $M; git diff --exit-code -- crates || rc=1
exit $rc
