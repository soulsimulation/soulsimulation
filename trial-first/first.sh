#!/usr/bin/env bash
# #10885, #10886 with the published release, as a stranger has it: git and Node, no Rust, no caddy, no sign-in, not CI.
set -uo pipefail
TAG=v0.200 RED=0
say() { printf '%s\n' "$*"; [ -z "${GITHUB_STEP_SUMMARY:-}" ] || printf '%s\n' "$*" >> "$SUM"; }
SUM=${GITHUB_STEP_SUMMARY:-/dev/null}
unset CI GITHUB_TOKEN GH_TOKEN
export PATH; PATH=$(node -p 'process.env.PATH.split(":").filter((d) => !["cargo", "caddy", "gh"].some((f) => require("fs").existsSync(d + "/" + f) && !require("fs").existsSync(d + "/git"))).join(":")')
export HOME; HOME=$(mktemp -d); W=$(mktemp -d); cd "$W"
say "machine: $(uname -sm), node $(node --version), $(git --version); cargo: $(command -v cargo || echo none), caddy: $(command -v caddy || echo none), gh: $(command -v gh || echo none)"
now() { date +%s; }
right() { if [ "$1" = 0 ]; then say "RIGHT $2"; else say "WRONG $2"; RED=1; fi; }
t=$(now); git clone -q --depth 1 --branch $TAG https://github.com/soulsimulation/soulsimulation || exit 1
cd soulsimulation; say "cloned $TAG in $(( $(now) - t )) s, $(du -sh . | cut -f1)"
R=v2/tools/dev/run.sh
echo "--- what it would do"; $R --copy pond-village --plan > plan 2>&1; rc=$?; cat plan; right $rc "--plan ends with $rc"
grep -q 'builds   nothing of the engine' plan; right $? "it would build nothing"
[ ! -e .local ] ; right $? "--plan wrote nothing"
echo "--- an old caddy"; mkdir "$W/old"; printf '#!/bin/sh\necho "v2.6.2 h1:made-up"\n' > "$W/old/caddy"; chmod +x "$W/old/caddy"
PATH="$W/old:$PATH" $R --copy pond-village --plan > old 2>&1; grep caddy old; grep -q 'yours is 2.6.2, too old' old; right $? "an old caddy on the path is named in the plan"
t=$(now); CADDY="$W/old/caddy" $R --copy pond-village > old 2>&1; rc=$?; cat old; [ $rc != 0 ] && grep -q 'it stops here, before anything is fetched or built' old && [ ! -e .local ]; right $? "an old caddy named in CADDY stops it before anything, exit $rc, $(( $(now) - t )) s"
up() { # <name>
  local log=$1.log t; t=$(now); $R --copy pond-village > "$log" 2>&1 & copy=$!
  until grep -q '^end ' "$log"; do kill -0 $copy 2> /dev/null && [ $(( $(now) - t )) -lt 900 ] || { cat "$log"; return 1; }; sleep 1; done
  took=$(( $(now) - t )); cat "$log"; soul=$(sed -n 's/^soul  \(.*\) look  .*/\1/p' "$log"); }
echo "--- the two lines"; up first; right $? "a first world is up in ${took:-?} s"
"$soul" act life:join --wait > /dev/null; t=$(now); "$soul" act bank-bench --wait > walk; "$soul" look > look
grep -Eo '"bank-bench \([^,]*, [0-2]\.[0-9]+ m( [NSEW]+)?\)"' look; right $? "its Soul walked to the bench in $(( $(now) - t )) s"
folder=$(dirname "$soul"); kill -TERM $copy; wait $copy; sleep 3; [ ! -e "$folder" ]; right $? "stopped: its folder is gone"
pgrep -fl "$folder" ; [ -z "$(pgrep -f "$folder")" ]; right $? "stopped: no program of it is left"
say "in the checkout now: $(du -sh .local v2/target 2>/dev/null | tr '\n' ' ')"
echo "--- again"; up again; right $? "a second start is up in ${took:-?} s"; grep -q 'fetches  nothing' again.log; right $? "it fetches nothing"; kill -TERM $copy; wait $copy
echo "--- one line of the engine changed, without Rust"
printf '\n// one line more\n' >> v2/crates/sim/src/gaits/mod.rs
$R --copy pond-village --plan > changed 2>&1; rc=$?; cat changed; [ $rc = 1 ] && grep -qi 'rust' changed; right $? "changed: the plan says it would be built and that Rust is missing, exit $rc"
t=$(now); $R --copy pond-village > changed 2>&1; rc=$?; cat changed; [ $rc != 0 ] && ! grep -q '^ready' changed; right $? "changed: without Rust it stops, exit $rc, $(( $(now) - t )) s"
exit $RED
