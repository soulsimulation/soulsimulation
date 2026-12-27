export CARGO_TARGET_DIR=$PWD/v2/target; cd v2; X=0; set +e; rustup component add rustfmt clippy > /dev/null 2>&1; cargo fmt; git diff > /tmp/fmt.patch; echo "FMT-PATCH"; head -300 /tmp/fmt.patch; echo "FMT-END"
t() { cargo test --locked -p worldd --test edit_served -- i11383 --test-threads 1 > /tmp/t.log 2>&1; r=$?; grep "^test \|^error\|^  *-->\|panicked\|it turned\|it is never\|test result" -A3 /tmp/t.log | head -60; return $r; }
echo "== now"; t || { X=1; echo "RED now"; }
echo "== red before, passing.rs of 30fac025ec"; N=30fac025ec63b4831e82d3e910b0c8c5cf1132a3; git fetch -q --depth 1 origin $N; git checkout -q $N -- crates/worldd/src/passing.rs; t | sed 's/^/REDBEFORE /'; git checkout -q HEAD -- crates/worldd/src/passing.rs
cargo clippy --locked -p worldd --test edit_served -- -D warnings > /tmp/c.log 2>&1 && echo "clippy ok" || { X=1; echo "RED clippy"; tail -40 /tmp/c.log; }
echo "result $X"; exit $X
