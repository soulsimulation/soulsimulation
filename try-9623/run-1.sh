#!/usr/bin/env bash
# A copy of main and a copy with the change, the same acts in both; then the test without and with the fix.
set -uo pipefail
M=$TRY/mine T0=$SECONDS
at() { echo; echo "===== [$(( (SECONDS - T0) / 60 )) min] $*"; }
at machine; df -h "$TRY" | tail -1; node --version; rustup --version 2>&1 | head -1; gh --version 2>&1 | head -1; caddy version 2>&1 | head -1
cd "$TRY/world" && git log -1 --format='%h %cd' && git status --short | head
unset CI   # run.sh builds another way (debug) when CI is set
export RUNNER_TEMP=${RUNNER_TEMP:-$TRY/tmp}; mkdir -p "$RUNNER_TEMP"
CADDY=$(bash .github/scripts/install-caddy.sh)/caddy && export CADDY && "$CADDY" version
command -v gh > /dev/null || { sudo apt-get update -qq; sudo apt-get install -y -qq gh; } 2>&1 | tail -2
git worktree add -q "$TRY/changed" HEAD && git -C "$TRY/changed" apply "$M/change.patch" && git -C "$TRY/changed" status --short

copy() { # copy <checkout> <label> <port>
  local log=$TRY/$2.log dir world
  ( cd "$1" && exec bash v2/tools/dev/run.sh --copy pond-village --port "$3" ) > "$log" 2>&1 &
  local started=$!
  while kill -0 $started 2> /dev/null && ! grep -q '^end ' "$log"; do sleep 2; done
  if ! grep -q '^end ' "$log"; then
    echo "$2: the copy did not start:"; tail -n 15 "$log"
    if grep -q 'pinned client' "$log" && [ -z "${SOUL_RELEASE_FROM:-}" ]; then
      v=$(node -p 'require(process.argv[1]).version' "$1/v2/client/release.json")
      export SOUL_RELEASE_FROM=https://github.com/soulsimulation/soul/releases/download/v$v/soul-client-$v.tar
      echo "again with SOUL_RELEASE_FROM=$SOUL_RELEASE_FROM"; copy "$@"; return
    fi
    return 1
  fi
  grep -E '^(ready|world|copy|soul|end) ' "$log"
  dir=$(sed -n 's/^soul  \(.*\)\/soul look.*/\1/p' "$log"); world=$(sed -n 's/^world \([^ ]*\).*/\1/p' "$log")
  node "$M/drive.mjs" "$dir" "$world" "$2" 2>&1 | tee "$TRY/$2.said"
  kill $started; wait $started 2> /dev/null
}
at "the copy of main"; copy "$TRY/world" main 7400 | cut -c1-1700 | tail -n 90
at "the copy with the change"; copy "$TRY/changed" changed 7500 | cut -c1-1700 | tail -n 90
df -h "$TRY" | tail -1

cd "$TRY/changed/v2"
at "the test, with main's words"; git -C "$TRY/changed" apply -R "$M/fix.patch"
git -C "$TRY/changed" status --short
timeout 35m cargo test -p gatewayd --test edit_buildsafe g1d_ > "$TRY/t1.log" 2>&1; echo "exit $?"; grep -vE '^ +(Compiling|Downloaded|Downloading)' "$TRY/t1.log" | cut -c1-900 | tail -n 22
at "the test, with the change"; git -C "$TRY/changed" apply "$M/fix.patch"; git -C "$TRY/changed" status --short
timeout 20m cargo test -p gatewayd --test edit_buildsafe > "$TRY/t2.log" 2>&1; echo "exit $?"; grep -vE '^ +(Compiling|Downloaded|Downloading)' "$TRY/t2.log" | cut -c1-600 | tail -n 22
cargo fmt --check > "$TRY/fmt.log" 2>&1; echo "cargo fmt --check: exit $?"; head -n 30 "$TRY/fmt.log"
(cd .. && node tools/changelog/compile.mjs --check 2>&1 | tail -n 4)
at "sim's safety tests"; df -h "$TRY" | tail -1
timeout 15m cargo test -p sim edit::safety > "$TRY/t3.log" 2>&1; echo "exit $?"; grep -E '^test result|FAILED|panicked|error' "$TRY/t3.log" | head -n 12
at done
