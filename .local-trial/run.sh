set -uo pipefail
bad=0
base=1b606bb10d5610af13a593daac39b2488dcbf5c9
git fetch -q --depth 60 origin "$GITHUB_REF"
git merge-base --is-ancestor $base HEAD && echo "base found" || bad=1
cd v2
q='^\s*(Compiling|Checking|Downloaded|Downloading|Fresh) '
out=$RUNNER_TEMP/out
step() { local name=$1; shift; echo "== $name"; "$@" > $out 2>&1; local c=$?; grep -vE "$q" $out | cut -c1-400 | tail -300; echo "$name exit $c"; [ "$c" = 0 ] || bad=1; }
fails() { local name=$1 at=$2 n=$3; shift 3; echo "== $name, where $n must fail at: $at"; "$@" > $out 2>&1; local c=$?; grep -vE "$q" $out | cut -c1-400 | tail -60; echo "$name exit $c"; if [ "$c" = 0 ] || [ "$(grep -cE -- "$at" $out)" != "$n" ]; then echo "$name did not fail so"; bad=1; fi; }
hub=crates/worldd/src/views/subscription.rs
step fmt cargo fmt --all --check
step apart cargo test -p worldd --locked --test listeners_apart --no-fail-fast -- --test-threads=1 --nocapture
step views cargo test -p worldd --locked --lib views
step worldd-views cargo test -p worldd --locked --test subscription --test hearing --test offers_view --test creator_notice --test body_word_view --test make_way_view --test own_entries_view --test catch_up --no-fail-fast
step gateway cargo test -p gatewayd --locked --lib --test views --no-fail-fast
python3 - $hub <<'P' || bad=1
import sys
p=sys.argv[1]; s=open(p).read(); a="s.behind.is_none() && s.taken(0) > s.budget"; assert s.count(a)==1
open(p,'w').write(s.replace(a,"s.behind.is_none() && s.taken(0) == u64::MAX"))
P
fails waits-without "bytes wait" 1 cargo test -p worldd --locked --lib i9515_what_is_said_to_one
git show $base:v2/$hub > $hub
fails rooms-without "^thread .*panicked" 2 cargo test -p worldd --locked --test listeners_apart --no-fail-fast -- --test-threads=1
git checkout -q -- crates
V2_QUICK_BASE=$base step quick bash tools/ci.sh quick
echo "all exit $bad"
exit $bad
