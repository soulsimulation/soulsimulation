set -uo pipefail
rc=0; cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" > /tmp/part.txt 2>&1; local c=$?
  grep -aE "^test .*FAILED|^test .*(beside|second_cup|clear_place|same_moment).*ok|test result|^error|^warning|^ +-->|^ +\||help:|note:|^[+-]|^Diff" /tmp/part.txt | tail -120 | cut -c1-500
  grep -aE -A5 "panicked at" /tmp/part.txt | cut -c1-900 | head -80
  [ $c = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "sim" cargo test -p sim --locked --lib; part "acts" cargo test -p worldd --locked --test acts; part "edit_served" cargo test -p worldd --locked --test edit_served; part "worldd lib" cargo test -p worldd --locked --lib
echo "rc $rc"
exit 0
