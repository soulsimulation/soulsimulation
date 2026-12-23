# node-only controls of the watcher: each takes one rule out, and the cases must fail
W=v2/tools/ops/watch/watch.mjs; T=${T:-v2/tools/ops/watch/watch.test.mjs}; bad=0
cp $W c-keep.mjs
command -v timeout > /dev/null || timeout() { shift; "$@"; }
out() { python3 - "$W" "$1" "$2" <<'P'
import sys
p, a, b = sys.argv[1:4]
s = open(p).read()
assert s.count(a) == 1, (p, a, s.count(a))
open(p, 'w').write(s.replace(a, b))
P
}
suite() { timeout 120 node --test --test-name-pattern="#9769" --test-reporter=spec $T > c-$1.txt 2>&1; r=$?; cp c-keep.mjs $W
  if [ $r = 0 ]; then echo "CONTROL $1 PASSED (it must fail)"; bad=1; else echo "control $1 fails, as it must:"; fi
  sed '/failing tests/,$d' c-$1.txt | grep -E "^✖" | cut -c1-170
  grep -q "^✖ #9769" c-$1.txt || { echo "  but no case of the alarm failed"; bad=1; }; }
out 'half = (n) => n >= 2 &&' 'half = (n) => n >= 99 &&'; suite each-world-by-itself
out 'seen[key] = all(down[key] && !over ? undefined : null);' 'seen[key] = all(null);'; suite not-knowing-is-well
out 'const n = r.length + unsure[c], stays = !!down[whole] && (half(n) || (n > 0 && n === judged) || !well[c]);' 'const n = r.length, stays = !!down[whole] && (half(n) || (n > 0 && n === judged));'; suite machine-not-knowing-is-well
out 'due: ms >= KEPT_MS' 'due: ms >= 0'; suite told-at-the-first-look
out 'ms: p.ms ?? t - first[r]' 'ms: Math.max(p.ms ?? 0, t - first[r])'; suite spells-add-up
out 'earlier.some((e) => e[c][r].well) ? t : (first[r] ?? t)' '(first[r] ?? t)'; suite a-look-that-saw-it-well-is-passed-over
out 'const behind = keptOf(state.behind)' 'const behind = {}'; suite a-run-without-an-answer-forgets
out "if (!had) now['backup setting'].bucket.bad = null;" ''; suite never-had-a-bucket-is-told
rm -f c-keep.mjs c-*.txt; exit $bad
