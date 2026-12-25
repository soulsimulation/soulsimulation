#!/bin/bash
# Each line of the change taken back or bent in turn, against the change's own tests: which of them notice.
set -uo pipefail
P=v2/crates/replica/src/stream/public.rs; T=v2/crates/replica/src/history/timeline.rs; W=apps/web/src/v2-engine/ground-versions.ts; K=apps/web/src/v2-engine/history-worker.ts
rust() { (cd v2; cargo test --locked -q -p replica --lib stream::public 2>&1; cargo test --locked -q -p replica --test history_timeline 2>&1; cargo test --locked -q -p archive --test large_ground dug 2>&1); }
page() { node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/ground-time.test.ts apps/web/src/v2-engine/history.test.ts 2>&1; }
one() { # name, file, from, to, which tests
  python3 -I - "$2" "$3" "$4" <<'P' || { echo "RD break $1: NOT MADE"; return; }
import sys
p,a,b=sys.argv[1:]; s=open(p).read()
if s.count(a)!=1: print('count',s.count(a)); sys.exit(1)
open(p,'w').write(s.replace(a,b))
P
  $5 > /tmp/b.txt; bad=$(grep -E '^test .*FAILED|^not ok|^✖|^error(\[|:)' /tmp/b.txt | sort -u | head -4 | cut -c1-150 | tr '\n' '|')
  echo "RD break $1: ${bad:-NOT NOTICED}"; git checkout -q -- "$2"
}
echo "RD as it is: $(rust | grep -E '^test result|FAILED' | tr '\n' ' ') $(page | grep -E '^. (pass|fail) ' | tr '\n' ' ')"
one 'rust-1 always whole' $P '&& w.len() > WHOLE_MOST)' '&& w.len() > (WHOLE_MOST << 20))' rust
one 'rust-2 cells rows' $P 'field_rows(&[decoded(&was)?], &row, false)?' 'field_rows(&[decoded(&was)?], &row, true)?' rust
one 'rust-3 small ones too' $P 'const WHOLE_MOST: usize = 64 << 10;' 'const WHOLE_MOST: usize = 0;' rust
one 'rust-4 any size of rows' $P 'if encoded(&rows)?.len() * 2 >= encoded(vb)?.len() {' 'if false && encoded(&rows)?.len() * 2 >= encoded(vb)?.len() {' rust
one 'rust-5 before the window forgotten' $T '                *was = now;' '                let _ = now;' rust
one 'rust-6 no field passes' $T 'return bad("field rows of no field");' 'continue;' rust
one 'rust-7 no row passes' $T 'return bad("field rows that replace no rows");' 'continue;' rust
one 'rust-8 not handed on' $T 'if !t.rows.is_empty() {' 'if false && !t.rows.is_empty() {' rust
one 'rust-9 a moment of rows alone dropped' $T 'removed.is_empty() && rows.is_empty())' 'removed.is_empty())' rust
one 'page-1 taken for whole' $W ', some: true })' ' })' page
one 'page-2 any node' $W ' && String(id) === of)' ')' page
one 'page-3 any field' $W 'if (Number(field) === TILES && ' 'if (' page
one 'page-4 no tile size' $W 'ground: { tileSize, tiles: tilesIn(rows) }' 'ground: { tiles: tilesIn(rows) }' page
one 'page-5 the rows not read' $W '(t.get(4) as unknown[][] | undefined) ?? []' '[] as unknown[][]' page
one 'page-6 the worker as before' $K 'sender.news(groundsOf(out))' 'sender.news([])' page
