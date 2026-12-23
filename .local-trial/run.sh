set -uo pipefail
bad=0
base=42536df8fedeabe647219eda22cbd8ede5476b3c
before=88f9993308451bfd0b7239de82d2de6264541242
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
git fetch -q --depth 60 origin "$GITHUB_REF" && git merge-base --is-ancestor $base HEAD && git cat-file -e $before && echo "base found" || bad=1
s=v2/crates/worldd/src/steps.rs
run() { local name=$1; shift; echo "== $name $(date +%T)"; "$@" > $RUNNER_TEMP/o 2>&1; code=$?; grep -vE "$q" $RUNNER_TEMP/o | cut -c1-600 | tail -${LINES_KEPT:-45}; echo "$name exit $code"; }
one() { run "$@"; [ $code = 0 ] || bad=1; }
# With a rule taken out the test must fail, for the reason named.
red() { local why=$1; shift; run "$@"; [ $code != 0 ] && grep -qE "$why" $RUNNER_TEMP/o && grep -q "test result: FAILED. 0 passed; 1 failed" $RUNNER_TEMP/o || { echo "NOT RED FOR THAT"; bad=1; }; }
taken() { git diff --quiet "$1" && { echo "nothing taken out"; bad=1; }; }
served() { (cd v2 && cargo test -p worldd --test edit_served --locked -- "$@"); }
visitors() { served member_bay::a_crew_of_the_bodies_visitors_wear_fills_every_place --exact --ignored --nocapture; }
# The moments at which the usual crew's parts go in, bay and shade: the same with the change and without it.
moments() { for t in member_bay::a1_ member_shade::; do served $t --nocapture --test-threads 1; done 2>&1 | grep -E "^[0-9]+ .*souls:(raised|fitted)" | sed -E 's/Id \{ scope[^}]*\}/ID/g' > "$1"; wc -l "$1"; }
LINES_KEPT=200 one format bash -c 'cd v2 && cargo fmt --all -- --check'
one stations bash -c 'cd v2 && cargo test -p worldd --lib --locked steps::'
LINES_KEPT=60 one visitors visitors
moments $RUNNER_TEMP/with
# Each body only where the entry says: a wider one is in the part's way.
sed -i 's/beside(across, \[back, front\], own)/beside(across, [back, front], [front_x, back_x])/' $s; taken $s
LINES_KEPT=25 red "site.occupied" everyone-as-the-entry-says visitors
git checkout -q HEAD -- $s
# Nobody is walked right onto its place.
sed -i 's/let walked = || !wide(c, key.1) || /let walked = || true || /' $s; taken $s
LINES_KEPT=25 red "grip-out-of-reach|site.occupied" nobody-right-onto-its-place visitors
git checkout -q HEAD -- $s
# The usual crew with the station rules as they were.
sed -i -e 's/beside(across, \[back, front\], own)/beside(across, [back, front], [front_x, back_x])/' -e 's/let walked = || !wide(c, key.1) || /let walked = || true || /' $s; taken $s
moments $RUNNER_TEMP/without
git checkout -q HEAD -- $s
cat $RUNNER_TEMP/with; [ -s $RUNNER_TEMP/with ] && cmp $RUNNER_TEMP/with $RUNNER_TEMP/without && echo "the usual crew's moments are the same" || { echo "MOMENTS DIFFER"; diff $RUNNER_TEMP/with $RUNNER_TEMP/without; bad=1; }
LINES_KEPT=60 one clippy bash -c 'cd v2 && cargo clippy -p worldd -p sim --all-targets --locked -- -D warnings'
LINES_KEPT=40 one near-it served member_bay:: member_shade:: member_beam:: member_frame:: member_wait:: two_bays:: step_out::
LINES_KEPT=25 one quick env V2_QUICK_BASE=$base bash -c 'cd v2 && bash tools/ci.sh quick'
echo "all exit $bad"
exit $bad
