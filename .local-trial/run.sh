set -uo pipefail
bad=0
base=595f4685f8fd325360478f23add462d956f8c37e
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 60 origin "$GITHUB_REF" && git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
b=v2/crates/worldd/src/bodies.rs; t=v2/crates/worldd/tests/edit_served/member_bay.rs
clean() { sed -E 's/Id \{ scope: Scope\(\[[^]]*\]\), counter: ([0-9]+) \}/#\1/g; s/Scope\(\[[^]]*\]\)/S/g'; }
run() { local name=$1; shift; echo "== $name $(date +%T)"; "$@" > $RUNNER_TEMP/o 2>&1; code=$?; grep -vE "$q" $RUNNER_TEMP/o | clean | cut -c1-600 | tail -${LINES_KEPT:-45}; echo "$name exit $code"; }
one() { run "$@"; [ $code = 0 ] || bad=1; }
# With a rule taken out the test must fail, for the reason named.
red() { local why=$1; shift; run "$@"; [ $code != 0 ] && grep -qE "$why" $RUNNER_TEMP/o && grep -q "test result: FAILED. 0 passed; 1 failed" $RUNNER_TEMP/o || { echo "NOT RED FOR THAT"; bad=1; }; }
taken() { git diff --quiet HEAD -- "$1" && { echo "nothing taken out"; bad=1; }; }
served() { (cd v2 && timeout 1300 cargo test -p worldd --test edit_served --locked -- "$@"); }
unit() { (cd v2 && cargo test -p worldd --lib --locked "$@"); }
four() { served member_bay::four_bodies_of_the_class_visitors_mostly_wear_fill_every_place --exact --ignored --nocapture; }
visitors() { served member_bay::a_crew_of_the_bodies_visitors_wear_fills_every_place --exact --ignored --nocapture; }
moments() { for x in member_bay::a1_ member_shade::; do served $x --nocapture --test-threads 1; done 2>&1 | grep -E "^[0-9]+ .*souls:(raised|fitted)" | sed -E 's/Id \{ scope[^}]*\}/ID/g' > "$1"; wc -l "$1"; }
LINES_KEPT=200 one format bash -c 'cd v2 && cargo fmt --all -- --check'
one bodies unit bodies::
one stations unit steps::
LINES_KEPT=90 one four-wide four
LINES_KEPT=40 one visitors visitors
moments $RUNNER_TEMP/with
# Nobody stands for the other: together, as before.
sed -i 's/        !clear(p, to_a, q) \&\& !clear(q, to_b, p)$/        false \&\& !clear(p, to_a, q) \&\& !clear(q, to_b, p)/' $b; taken $b
LINES_KEPT=15 red "i8145_two_in_each" together-unit unit bodies::taken_tests::i8145_two_in_each_others_way_go_one_after_the_other_and_others_together -- --exact
# What the build then says, and when: the test's own limit is moved to read on.
python3 - <<'P'
p='v2/crates/worldd/tests/edit_served/member_bay.rs'
s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
sub('''                                panic!(
                                    "{} us before {remaining}''','''                                eprintln!(
                                    "{} us before {remaining}''')
sub("world_since(&w, progress) < Duration::from_secs(90),","world_since(&w, progress) < Duration::from_secs(300),")
open(p,'w').write(s)
P
taken $t
LINES_KEPT=60 run together-served four
git checkout -q HEAD -- $b $t
# The same one each time.
sed -i 's/                off.rotate_left(turn);/                off.rotate_left(0 * turn);/' $b; taken $b
LINES_KEPT=15 red "i8145_two_in_each" always-the-same-first unit bodies::taken_tests::i8145_two_in_each_others_way_go_one_after_the_other_and_others_together -- --exact
# The usual crew with the walks as they were.
git checkout -q $base -- v2/crates/worldd/src; git diff --quiet HEAD -- v2/crates/worldd/src && { echo "nothing taken out"; bad=1; }
moments $RUNNER_TEMP/without
git checkout -q HEAD -- v2/crates/worldd/src; git diff --quiet HEAD || { echo "not put back"; bad=1; }
cat $RUNNER_TEMP/with; [ -s $RUNNER_TEMP/with ] && cmp $RUNNER_TEMP/with $RUNNER_TEMP/without && echo "the usual crew's moments are the same" || { echo "MOMENTS DIFFER"; diff $RUNNER_TEMP/with $RUNNER_TEMP/without; bad=1; }
LINES_KEPT=60 one clippy bash -c 'cd v2 && cargo clippy -p worldd -p sim --all-targets --locked -- -D warnings'
echo "all exit $bad"
exit $bad
