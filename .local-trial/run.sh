set -uo pipefail
bad=0
base=6b67eab31ecafdb172b5a909d82793c3f2ba4e9c
git fetch -q --depth 60 origin "$GITHUB_REF"
git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
out=$RUNNER_TEMP/out
step() { local name=$1; shift; echo "== $name"; "$@" > $out 2>&1; local c=$?; grep -vE "$q" $out | cut -c1-400 | tail -300; echo "$name exit $c"; [ "$c" = 0 ] || bad=1; }
fails() { local name=$1 at=$2; shift 2; echo "== $name, which must fail at: $at"; "$@" > $out 2>&1; local c=$?; grep -vE "$q" $out | cut -c1-400 | tail -40; echo "$name exit $c"; if [ "$c" = 0 ] || ! grep -qF -- "$at" $out; then echo "$name did not fail so"; bad=1; fi; }
swap() { python3 - "$@" <<'P' || { echo "swap failed"; bad=1; }
import sys
p,a,b=sys.argv[1:]; s=open(p).read(); assert s.count(a)==1,(p,s.count(a)); open(p,'w').write(s.replace(a,b))
P
}
served() { cargo test -p worldd --locked --test words_over_restart --no-fail-fast "$@" -- --test-threads=1 --nocapture; }
hub=crates/worldd/src/views/subscription.rs
V2_QUICK_BASE=$base step quick bash tools/ci.sh quick
step views cargo test -p worldd --locked --lib views
step served served
echo "== two rules off (seconds with no tick; a number used again): the log's end alone tells the late gateway"
swap $hub 'if self.said_from.is_some() && self.reached < last {' 'if self.said_from.is_none() && self.reached < last {'
swap crates/gatewayd/src/inbox_store.rs "back |= rest.is_empty() || rest.starts_with('-');" 'back |= rest.is_empty() && !rest.is_empty();'
for n in 1 2 3; do step late-by-the-logs-end-$n served i9515_a_gateway_after; done
swap crates/worldd/src/serve.rs '    feed.log_ends();
' ''
for n in 1 2 3; do fails late-with-none-$n "it cannot know that" served i9515_a_gateway_after; done
git checkout -q -- crates
swap $hub 'self.log_end = Some(self.said_from.map_or(i64::MIN, |_| self.reached));' 'self.log_end = None;'
fails hub-without-the-logs-end "failed: 24" cargo test -p worldd --locked --lib i9515_what_was_addressed
git checkout -q -- crates
swap $hub 'while full <= self.budget {' 'while full < u64::MAX {'
fails catch-up-without-its-bound "bytes wait" cargo test -p worldd --locked --lib i9515_much_that_was_missed
git checkout -q -- crates
echo "all exit $bad"
exit $bad
