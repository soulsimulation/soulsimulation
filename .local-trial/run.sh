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
# The two new cases on the code before them: they must fail there, so this step does not count.
git checkout -q $before -- crates/gatewayd/src crates/worldd/src
keep=$bad
step late-before $served i9515_a_gateway_after_a_world_back
step name-before $served i9515_words_said_to_a_name
bad=$keep
echo "all exit $bad"
exit $bad
