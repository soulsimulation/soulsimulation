cd v2
run() { # name
  cargo test -q -p sim --release --locked --test turns --test stair_meeting --no-run 2>&1 | grep -E "^(error|warning)" -A8 | head -40
  SEEDS=1-100 cargo test -q -p sim --release --locked --test turns zz_measure -- --ignored --nocapture 2>&1 | grep -a MEAS | sed "s/^/$1 /"
  SEEDS=1-200 PACKED=1 cargo test -q -p sim --release --locked --test turns zz_measure -- --ignored --nocapture 2>&1 | grep -a MEAS | sed "s/^/$1 /"
  cargo test -q -p sim --release --locked --test stair_meeting -- --ignored --nocapture 2>&1 | grep -a "^MEET" | sed "s/^/$1 /"
}
run mine
git show 4489457250:v2/crates/skills/src/route.rs > crates/skills/src/route.rs
run main
echo DONE
