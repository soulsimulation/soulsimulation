set -uo pipefail
bad=0
cd v2
store=crates/gatewayd/src/inbox_store.rs
hub=crates/worldd/src/views/subscription.rs
# without <name> <file> <from> <to> <crate> <test>: the test passes as it is, and fails with the one change.
without() {
  python3 - "$2" "$3" "$4" <<'P' || { bad=1; return; }
import sys
p, a, b = sys.argv[1:]
s = open(p).read()
assert s.count(a) == 1, (s.count(a), a)
open(p, 'w').write(s.replace(a, b))
P
  git diff -U0 -- "$2" | grep '^[-+] '
  cargo test -p "$5" --locked --lib "$6" > /tmp/m.txt 2>&1; local c=$?
  grep -E "^error(\[|:)|panicked|^test result|^  left|^ right|a word was let go" /tmp/m.txt | cut -c1-200
  if [ "$c" != 0 ] && grep -q "^test result: FAILED. 0 passed; 1 failed" /tmp/m.txt; then echo "$1: fails without it"; else echo "$1: NOT SHOWN"; bad=1; fi
  git checkout -q -- "$2"
}
for t in "gatewayd i9515_a_word_let_go_just_before" "gatewayd i9515_another_word_under_an_id" "worldd i9515_what_was_addressed_to_it_is_sent_again"; do
  set -- $t; cargo test -p "$1" --locked --lib "$2" 2>&1 | grep "^test result"; [ "${PIPESTATUS[0]}" = 0 ] || bad=1
done
without overflow $store 'if u64::try_from(overflow) == Ok(e.overflow) {' 'if u64::try_from(overflow).is_ok() {' gatewayd i9515_a_word_let_go_just_before
without hole $hub 'let whole = !ahead && !hole &&' 'let whole = !ahead && (!hole || hole) &&' worldd i9515_what_was_addressed_to_it_is_sent_again
without earlier-time $store 'if *id == own || rest.is_empty() && item.said_at <= *at {' 'if *id == own || item.said_at <= *at {' gatewayd i9515_another_word_under_an_id
echo "all exit $bad"
exit $bad
