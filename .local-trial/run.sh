set -uo pipefail
rc=0; cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*(beside|second_cup|clear_place|same_moment).*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:|^[+-]|^Diff" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -80
  [ $c = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "set-downs" cargo test -p sim --locked --lib -- setdown
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "served cups" cargo test -p worldd --locked --test edit_served -- second_cup
part "served places" cargo test -p worldd --locked --test edit_served -- clear_place
part "same moment" cargo test -p worldd --locked --test acts -- same_moment
[ -z "${ALL:-}" ] || { part "sim" cargo test -p sim --locked --lib; part "acts" cargo test -p worldd --locked --test acts; part "edit_served" cargo test -p worldd --locked --test edit_served; part "worldd lib" cargo test -p worldd --locked --lib; }
echo "rc $rc"
cat > /tmp/mut.py <<'PY'
import sys
p='crates/sim/src/setdown/mod.rs'
M={
'0 no rule':('    let Some(id) = a.anchor.filter(|_| by_a_thing(a.word)) else {','    let Some(id) = a.anchor.filter(|_| false && by_a_thing(a.word)) else {'),
'1 no height':('const GOES_ON_TOPS: i64 = 550_000;','const GOES_ON_TOPS: i64 = 9_550_000;'),
'2 made-for places refuse':('&& slot.is_none_or(general)','&& (true || slot.is_none_or(general))'),
'3 not ones to use':('if replica::who_may::private_to(tree, b.on, a.soul).is_some() ||','if false && replica::who_may::private_to(tree, b.on, a.soul).is_some() ||'),
'4 bodies':('                by.is_some()\n                    && b.y','                false && by.is_some()\n                    && b.y'),
'5 its own half first':('        tops.sort_by_key(|top| !its(top));','        tops.sort_by_key(|top| its(top) && false);'),
'6 under way':('        if crate::ground::scene::carried(tree, h) {\n            return None;\n        }\n        up =','        if false && crate::ground::scene::carried(tree, h) {\n            return None;\n        }\n        up ='),
'7 facing':('        return Ok(again.unwrap_or(first));','        let _ = again;\n        return Ok(first);'),
'8 empty top':('        Err(r) if r.name == NO_ROOM => Ok(None),\n        Err(r) => Err(r),\n        Ok(_) => Ok(Some(b)),','        Err(r) if r.name == NO_ROOM => Ok(Some(b)),\n        Err(r) => Err(r),\n        Ok(_) => Ok(Some(b)),'),
}
s=open(p).read()
for k,(a,b) in M.items(): assert s.count(a)==1,(k,s.count(a))
if len(sys.argv)>1:
    k=[k for k in M if k.startswith(sys.argv[1])][0]; a,b=M[k]; open(p,'w').write(s.replace(a,b)); print('== CHANGED:',k)
PY
cp crates/sim/src/setdown/mod.rs /tmp/mod.rs
for m in 0 1 2 3 4 5 6 7 8; do cp /tmp/mod.rs crates/sim/src/setdown/mod.rs; python3 /tmp/mut.py $m; cargo test -p sim --locked --lib -- setdown::tests::beside 2>&1 | grep -aE '^test .*FAILED|test result|^error'; done
cp /tmp/mod.rs crates/sim/src/setdown/mod.rs; python3 /tmp/mut.py 2; part 'served, made-for places refuse (must fail)' cargo test -p worldd --locked --test edit_served -- second_cup
exit 0
