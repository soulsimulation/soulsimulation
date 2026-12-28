# rows of the net, then the six take-aparts of the forty that stop without it. In v2/.
set -uo pipefail
cargo test -p worldd --test edit_served --locked --no-run > build.log 2>&1 || { grep -aE '^(error|warning)' -A14 build.log | head -150; exit 1; }
B=$(cargo test -p worldd --test edit_served --locked --no-run --message-format=json 2>/dev/null | python3 -c 'import sys,json
for l in sys.stdin:
    if l[0]=="{":
        d=json.loads(l)
        if d.get("executable") and d["target"]["name"]=="edit_served": print(d["executable"])' | tail -1); echo "binary $B"; cd crates/worldd
"$B" --nocapture --test-threads=2 --include-ignored i11485 > /tmp/one 2>&1; c=$?
grep -aE '^test .*(ok|FAILED)$|^test result|panicked' -A2 /tmp/one | cut -c1-500
one() { f=/tmp/down.$1; DOWN_ROW="deck_single 6 $1" timeout 1500 "$B" --nocapture --ignored storeys_down::down_row > $f 2>&1; r=$?
  echo "down ROW $1 | complete $([ $r = 0 ] && echo yes || echo no) | $(grep -a '^RESULT' $f | head -1 | cut -c1-400) | backs-out $(grep -ac 'waits member.backs-out' $f) | $(grep -a -m1 'waits member.backs-out' $f | cut -c1-500)"; }
export -f one; export B; printf '%s\n' 9 11 17 19 25 27 | xargs -P 4 -I{} bash -c 'one {}'
exit $c
