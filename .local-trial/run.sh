# The store's test for words let go just before a stop, on the code before it (71e697d0): it must fail there, on what it asks.
set -uo pipefail
bad=0
before=71e697d0feedf52c05d88f6fc9a7baa8c13ebcd3
git fetch -q --depth 20 origin "$GITHUB_REF"
cd v2
store=crates/gatewayd/src/inbox_store.rs
cp $store /tmp/new.rs
git checkout -q $before -- crates/gatewayd/src || exit 1
git diff --quiet $before -- crates/gatewayd/src && echo "the code before"
python3 - $store <<'P' || exit 1
import sys
new = open('/tmp/new.rs').read()
name = '    fn i9515_a_word_let_go_just_before_a_restart_is_a_gap_after_it() {\n'
assert new.count(name) == 1
start = new.index(name)
test = '    #[test]\n' + new[start:new.index('\n    }\n', start) + 7]
# The old store takes the world itself, the new one a hash of whom it hears for.
a, b = 'let of = sha256(b"world");', 'let of = Hash::of(replica::ids::Purpose::Fixture, b"world");'
assert test.count(a) == 1
p = sys.argv[1]
old = open(p).read()
mark = '    /// #9515: a world back from an older state gives a new word the id of an old one.'
assert old.count(mark) == 1
open(p, 'w').write(old.replace(mark, test.replace(a, b) + mark))
P
git diff --stat $before -- crates/gatewayd/src
cargo test -p gatewayd --locked --lib i9515_a_word_let_go_just_before > /tmp/o.txt 2>&1; c=$?
grep -E "^error|panicked|^a word|^test " /tmp/o.txt | cut -c1-250; grep -A2 panicked /tmp/o.txt | head -5
echo "on the code before: exit $c (it must fail)"
[ "$c" != 0 ] && grep -q "a word was let go" /tmp/o.txt && grep -q "0 passed; 1 failed" /tmp/o.txt || bad=1
echo "all exit $bad"
exit $bad
