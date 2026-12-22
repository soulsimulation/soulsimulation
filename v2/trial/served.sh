cd v2
one() {
  for m in 1700 1250; do
    echo "TRIAL $1 $m"
    CLEAR_AT=450 END=positive LEAVE=1600 MOVE=$m DX=600 DZ=-300 CLOUD=control SERVED_ECHO=1 cargo test -p worldd --release --locked --test edit_served i9385_rail -- --nocapture 2>&1 | grep -aE "^error|CHECK (walk|ask|answer|final|pending|motion|rail (ending|said|phase)|ground|joined|leave|travelled 4)|test result|panicked" | sed "s/^/$1 $m /"
  done
}
one mine
git show 4489457250:v2/crates/sim/src/unstick/mod.rs > crates/sim/src/unstick/mod.rs
one main
cargo test -p worldd --release --locked --test acts -- i9409 2>&1 | grep -aE "^error|^test |panicked|arrives|force|result" | sed "s/^/main new-tests /"
echo DONE
