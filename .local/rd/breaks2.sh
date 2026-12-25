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
brk "a fork gathers on" "$L" 's/let gathers = self\.left_out != Some\(start\);/let gathers = true;/' lib
brk "an own world gathers on" "$L" 's/\n\s*&& self\.left_out != Some\(\*start\)//' lib
brk "a fork's feed is not weighed" "$L" 's/if result\.is_ok\(\) \{\s*self\.weigh\(bytes\.len\(\)\)\?;\s*\}//' lib
brk "an own world's feed is not weighed" "$L" 's/self\.weigh\(bytes\.len\(\)\)\?;(\s*Ok\(done\))/$1/' lib
brk "a fork lets nothing go" "$L" 's/\(open\.view, open\.rows\) = \(nothing, Vec::new\(\)\);/let _ = (open, nothing);/' lib
brk "an own world lets nothing go" "$L" 's/open\.2 = nothing;/let _ = (open, nothing);/' lib
brk "the weight goes on over windows" "$L" 's/self\.weight = 0;//g' lib
brk "a stale one waits for its minute's end" "$L" 's/ \|\| left_out == Some\(found\.start\)//' lib
brk "one byte less is let through" "$L" 's/if self\.weight <= BUNDLE_MOST/if self.weight < BUNDLE_MOST/' lib
brk "it is not said while it runs" "$S" 's/say_left_out\(&mut a\);//g' srv
cp "$RUNNER_TEMP/lib.rs" "$L"; cp "$RUNNER_TEMP/serve.rs" "$S"
