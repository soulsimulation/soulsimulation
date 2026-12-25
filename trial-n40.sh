# Worlds made by an older build (the branch's name says which), turned by this one, with the real `deploy`.
set -uo pipefail
case $GITHUB_REF_NAME in *197*) OLD=v0.197 ;; *198*) OLD=9dacf0f4d6d1089f28a3353cbaa8642e0d33f4ac ;; *tonight*) OLD=a1d6ba88a041995ad726474fb6934ac06db08457 ;; *) exit 2 ;; esac
new=$PWD; out=/tmp/tb; mkdir -p "$out/bin" "$new/v2/target/older"
git worktree add -q --detach "$RUNNER_TEMP/old" "$OLD" || exit 1
old=$RUNNER_TEMP/old; keep=$new/v2/target/older/worldd-$(git -C "$old" rev-parse HEAD)
export CARGO_INCREMENTAL=0
if [ ! -x "$keep" ]; then (cd "$old/v2" && cargo build --release --locked -p worldd --bin worldd) && cp "$old/v2/target/release/worldd" "$keep" || exit 1; rm -rf "$old/v2/target"; fi
cutter=$new/v2/target/older/cutter-$(git -C "$old" rev-parse HEAD)
if [ ! -x "$cutter" ]; then
  sed -i 's/^pub const TARGET: usize = 64 << 20;$/pub const TARGET: usize = 64 << 10;/' "$old/v2/tools/archive/src/lib.rs"
  grep -q '^pub const TARGET: usize = 64 << 10;$' "$old/v2/tools/archive/src/lib.rs" || exit 1
  (cd "$old/v2" && cargo build --release --locked -p worldd --bin worldd) && cp "$old/v2/target/release/worldd" "$cutter" || exit 1; rm -rf "$old/v2/target"
fi
maker=$keep; kinds=$old/content/kinds
if [ "$OLD" != v0.197 ] && [[ $GITHUB_REF_NAME = *tonight* ]]; then
  # That build makes its own worlds in blocks: this one is made by 0.197, from 0.197's kinds.
  git worktree add -q --detach "$RUNNER_TEMP/maker" v0.197 || exit 1
  maker=$new/v2/target/older/maker-0197; kinds=$RUNNER_TEMP/maker/content/kinds
  [ -x "$maker" ] || { (cd "$RUNNER_TEMP/maker/v2" && cargo build --release --locked -p worldd --bin worldd) && cp "$RUNNER_TEMP/maker/v2/target/release/worldd" "$maker" || exit 1; rm -rf "$RUNNER_TEMP/maker/v2/target"; }
fi
cd "$new/v2"
cargo build --release --locked -p worldd --bin worldd && cargo build --release --locked -p supervisor --bin supervisor && cargo build --release --locked -p ops --bin deploy --bin ops || exit 1
cp target/release/worldd target/release/supervisor target/release/deploy target/release/ops "$out/bin/"
echo "older $(git -C "$old" rev-parse HEAD), new $(git rev-parse HEAD)"; sha256sum "$keep" "$cutter" "$out/bin/"*
cargo test --release --locked -p worldd --test turned_there --no-run || exit 1
export THERE_OLD="$keep" THERE_NEW="$out/bin/worldd" THERE_BIN="$out/bin" THERE_OUT="$out" THERE_CUTTER="$cutter"
export THERE_MAKER="$maker" THERE_OLD_KINDS="$kinds" THERE_NEW_KINDS="$new/content/kinds"
failed=0
for t in ${TESTS:-a_small_world_is_turned a_world_whose_log_was_cut_is_turned a_world_with_a_ground_of_8_mb_is_turned}; do
  timeout 2400 cargo test --release --locked -p worldd --test turned_there -- --ignored --nocapture --exact "$t" 2>&1 | tee "$RUNNER_TEMP/kept/$t.txt" || failed=1
  grep -q '^test result: ok. 1 passed' "$RUNNER_TEMP/kept/$t.txt" || { echo "failed: $t"; failed=1; }
done
for f in "$out"/*/unit/log; do cp "$f" "$RUNNER_TEMP/kept/$(basename "$(dirname "$(dirname "$f")")")-unit.log"; done
echo "--- every question"
grep -hE '^(ASK|SEEN|SCENE|NOT ASKED)' "$RUNNER_TEMP"/kept/*.txt | cut -c1-600
exit $failed
