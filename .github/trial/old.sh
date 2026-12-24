# Trial only. A log with a step too long in it, made by the engine from before the mend, is served by this one.
set -eu
old="$RUNNER_TEMP/oldtree"; keep="$RUNNER_TEMP/oldlogs"; mkdir -p "$keep"
git fetch -q --depth 1 origin 524ad12a8b7f3c5dbb652f3f98072119410f86eb
git worktree add -q "$old" FETCH_HEAD
cp crates/worldd/tests/driven.rs "$old/v2/crates/worldd/tests/driven.rs"
if (cd "$old/v2" && DRIVEN_DIR="$keep" CARGO_TARGET_DIR="$RUNNER_TEMP/oldtarget" cargo test -p worldd --test driven --locked -- --nocapture whoever_asks) > "$RUNNER_TEMP/old.txt" 2>&1; then
  tail -20 "$RUNNER_TEMP/old.txt"; echo "SETUP: the old one made no such log"; exit 1
fi
grep -a "^ride \|beside it each time" "$RUNNER_TEMP/old.txt" || { tail -40 "$RUNNER_TEMP/old.txt"; exit 1; }
cp ../.github/trial/old_log.rs crates/worldd/tests/old_log.rs
OLD_LOG="$(ls -d "$keep"/driven-asks-off-*/w)" cargo test -p worldd --test old_log --locked -- --nocapture
