cd v2
run() {
  cargo test -q -p sim --release --locked --test turns --no-run 2>&1 | grep -E "^(error|warning)" -A8 | head -40
  SEEDS=${CROSS:-1-200} cargo test -q -p sim --release --locked --test turns zz_measure -- --ignored --nocapture 2>&1 | grep -aE "MEAS|KIND|WHEN" | sed "s/^/$1 /"
  [ -n "$PACK" ] && SEEDS=$PACK PACKED=1 cargo test -q -p sim --release --locked --test turns zz_measure -- --ignored --nocapture 2>&1 | grep -aE "MEAS|KIND|WHEN" | sed "s/^/$1 /"
}
for f in trial/route.*.rs; do n=${f#trial/route.}; cp $f crates/skills/src/route.rs; run ${n%.rs}; done
echo DONE
