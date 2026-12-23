#!/usr/bin/env bash
# TRIAL, never merged (#9252): the full place (sim, spots a2_5) on main's walk (0) and forms 5, 9 and 10, who still
# walks late and round whom. The first of 9 and 10 that passes is measured in full (out-place/new), all of sim and skills
# with it first.
set -uo pipefail
mkdir -p out-place; export OUT=$PWD/out-place V2=$PWD CARGO_TERM_COLOR=never
cargo test --release --locked --no-run -p skills -p sim >"$OUT/build.log" 2>&1 || { grep -E '^error' -A14 "$OUT/build.log"; echo "NOT BUILT"; exit 1; }
cargo test --release --locked --no-run -p worldd --lib --test acts >"$OUT/build-worldd.log" 2>&1 || { grep -E '^error' -A14 "$OUT/build-worldd.log"; echo "NOT BUILT"; exit 1; }
touch "$OUT/built"
B=$V2/$(sed -n 's#.*Executable tests/spots.rs (\(target/[^)]*\)).*#\1#p' "$OUT/build.log" | head -1); [ -x "$B" ] || { echo "no spots"; exit 1; }
for v in 0 5 9 10; do
  (cd crates/sim && L2V=$v L2DUMP=1 "$B" --exact a2_5_walkers_beyond_a_full_place_end_done_on_overflow_points --nocapture 2>&1) | gzip >"$OUT/place-$v.gz"
  echo "form $v: $(zcat "$OUT/place-$v.gz" | grep -a '^ALL ENDED\|^A2-5\|^test result' | tr '\n' ' ') ways round $(zcat "$OUT/place-$v.gz" | grep -ac '^R ')"
  if [ "$v" -ge 9 ] && [ ! -e "$OUT/new" ] && zcat "$OUT/place-$v.gz" | grep -aq '^test result: ok'; then echo "$v" >"$OUT/new"; fi
done
[ -e "$OUT/new" ] || { echo "MISSED: neither 9 nor 10 passes"; exit 1; }
NEW=$(cat "$OUT/new"); echo "== form $NEW goes on: all of sim and skills with it"
L2V=$NEW cargo test --release --locked --no-fail-fast -p skills -p sim >"$OUT/suites.txt" 2>&1; code=$?
grep -a '^test result\|\.\.\. FAILED\|panicked at' "$OUT/suites.txt" | sort | uniq -c | sort -rn | cut -c1-200 | head -40
exit $code
