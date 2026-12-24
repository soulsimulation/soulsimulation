#!/usr/bin/env bash
# One arm of a trial: arm.sh <main|mine|t3|t2|t5|t1|t4>. Every exit code is printed; the last line decides.
set -uo pipefail
arm=$1; T="$GITHUB_WORKSPACE/trial"; codes=""; bad=0
run() { local name=$1; shift; echo "::group::$name"; "$@" 2>&1 | tee "$RUNNER_TEMP/$name.log" | tail -400; local c=${PIPESTATUS[0]}; echo "::endgroup::"; echo "$name: exit $c"; codes="$codes $name=$c"; return "$c"; }
want() { run "$@" || bad=1; }
case "$arm" in
main | mine | t3)
  [ "$arm" = main ] || git apply "$T/$arm.patch" || exit 1
  git diff --stat
  if [ "$arm" = t3 ]; then
    cd v2; want fmt cargo fmt --all --check; want clippy cargo clippy -p worldd --all-targets --locked -- -D warnings
    want own-words cargo test -p worldd --test words --locked --no-fail-fast; cd ..
  fi
  cat "$T/check3.rs" >> v2/crates/worldd/tests/words.rs
  cd v2
  run check cargo test -p worldd --test words --locked --no-fail-fast n12; c=$?
  L="$RUNNER_TEMP/check.log"
  if [ "$arm" = main ]; then
    # Main must be red, and for the right reason: it was built, the blank lines were taken, the empty description too.
    grep -q '^test n12_a_blank_line_is_not_said \.\.\. FAILED' "$L" && grep -q 'N12 taken though blank' "$L" && grep -q '^test n12_an_empty_description_is_taken \.\.\. ok' "$L" && [ $c != 0 ] || { echo "main is NOT red as it must be"; bad=1; }
  else
    [ $c = 0 ] && grep -q '^test result: ok. 2 passed' "$L" || bad=1
  fi ;;
t2 | t5)
  git apply "$T/$arm.patch" || exit 1
  git diff --stat
  want entry node --test --test-concurrency=4 tools/entry/*.test.mjs
  want form-rules node --test --test-concurrency=4 packages/form-rules/src/*.test.ts
  want prove node tools/entry/prove.mjs content/kinds/kitchen/kettle.json
  want launcher node --test tools/world-launcher/soul/can-i.test.mjs tools/world-launcher/soul/how.test.mjs tools/world-launcher/soul/card-search.test.mjs
  want changelog node tools/changelog/compile.mjs --check
  cd v2; want rust-rules cargo test -p replica --locked --test rules; want rust-who cargo test -p replica --locked --lib who_may; want rust-acts cargo test -p worldd --locked --lib acts:: ;;
t1 | t4)
  case "$arm" in t1) base=85099454101075b63568dc9a6bc4d3e35860c0a3 ;; t4) base=cfe9f14305ee2d3aa7dc757356b13d666145faf2 ;; esac
  git clone -q https://github.com/soulsimulation/soul.git "$RUNNER_TEMP/soul"; cd "$RUNNER_TEMP/soul" || exit 1
  git -c advice.detachedHead=false checkout -q "$base" && git apply "$T/$arm.patch" || exit 1
  git diff --stat
  npm install --no-audit --no-fund >/dev/null && node tools/kit.mjs fetch || exit 1
  want client-tests npm test
  grep -aE '^\s*(✖|not ok)' "$RUNNER_TEMP/client-tests.log" | sort -u | head -40 ;;
esac
echo "EXITS arm=$arm$codes bad=$bad"
exit "$bad"
