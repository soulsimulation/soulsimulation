set -uo pipefail
bad=0
base=650a7b419917cb1e5b4cedc075780393dd225612
before=71e697d0feedf52c05d88f6fc9a7baa8c13ebcd3
git fetch -q --depth 20 origin "$GITHUB_REF"
git merge-base --is-ancestor $base HEAD && git merge-base --is-ancestor $before HEAD && echo "base found" || bad=1
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
step() { local name=$1; shift; echo "== $name"; "$@" 2>&1 | grep -vE "$q" | cut -c1-400 | tail -400; local c=${PIPESTATUS[0]}; echo "$name exit $c"; [ "$c" = 0 ] || bad=1; }
V2_QUICK_BASE=$base step quick bash tools/ci.sh quick
step gatewayd cargo test -p gatewayd --locked --lib inbox
step subscription cargo test -p worldd --locked --lib subscription
served="cargo test -p worldd --locked --test words_over_restart --no-fail-fast -- --test-threads=1 --nocapture"
step served $served
step served-again $served
# The two new cases on the code before them: they must fail there, on what the inbox says and on nothing else.
git checkout -q $before -- crates/gatewayd/src crates/worldd/src || bad=1
git diff --quiet $before -- crates/gatewayd/src crates/worldd/src && echo "the code before" || bad=1
fails() {
  echo "== $1"; $served $2 > /tmp/before.txt 2>&1; local c=$?
  grep -vE "$q" /tmp/before.txt | cut -c1-400 | tail -80; echo "$1 exit $c (it must fail)"
  [ "$c" != 0 ] && grep -q "$3" /tmp/before.txt || bad=1
}
fails late-before i9515_a_gateway_after_a_world_back "it cannot know that"
fails name-before i9515_words_said_to_a_name "lines lost in silence"
echo "all exit $bad"
exit $bad
