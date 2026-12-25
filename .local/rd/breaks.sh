#!/usr/bin/env bash
# breaks.sh: each part of the change taken out by itself; its tests have to fail then.
set -uo pipefail
cd head/v2 || exit 1
L=tools/archive/src/lib.rs S=crates/worldd/src/serve.rs
cp "$L" "$RUNNER_TEMP/lib.rs"; cp "$S" "$RUNNER_TEMP/serve.rs"
lib() { timeout 900 cargo test --release --locked -p archive --test large_ground too_large 2>&1 | grep -aE "^test |^error|test result|panicked at" | cut -c1-170; }
srv() { timeout 1500 cargo test --locked -p worldd too_large 2>&1 | grep -aE "^test |^error|test result: F|panicked at" | cut -c1-170; }
brk() { # <what> <file> <perl> <tests>
  [ "$4" = "$WHICH" ] || return 0
  echo "== $1"
  cp "$RUNNER_TEMP/lib.rs" "$L"; cp "$RUNNER_TEMP/serve.rs" "$S"
  perl -0pi -e "$3" "$2"
  if cmp -s "$L" "$RUNNER_TEMP/lib.rs" && cmp -s "$S" "$RUNNER_TEMP/serve.rs"; then echo "NOTHING BROKEN"; return; fi
  $4
}
WHICH=${1:?lib or srv}
echo "== as it is, $WHICH"; $WHICH; df -h . | tail -1
brk "a too large minute is made" "$L" 's/if made\.bytes\(\)\.len\(\) <= BUNDLE_MOST/if made.bytes().len() <= usize::MAX/' lib
brk "one byte less is let through" "$L" 's/if made\.bytes\(\)\.len\(\) <= BUNDLE_MOST/if made.bytes().len() < BUNDLE_MOST/' lib
brk "the hash is not asked" "$L" 's/is_some_and\(is\)/is_some()/' lib
brk "whole or not is not asked" "$L" 's/ && inflated_hash\(stored\)\.is_some_and\(is\)//' lib
brk "left out is not kept in mind" "$L" 's/self\.left_out = Some\(made\.start\);//' lib
brk "a start does not pass over it" "$S" 's/if e\.name == archive::TOO_LARGE/if e.name == "none"/' srv
brk "it is not said while it runs" "$S" 's/say_left_out\(&mut a\);//g' srv
cp "$RUNNER_TEMP/lib.rs" "$L"; cp "$RUNNER_TEMP/serve.rs" "$S"
