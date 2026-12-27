cd v2; set +e; rustup component add rustfmt clippy > /dev/null 2>&1; X=0; cargo fmt --all --check || { X=1; echo "RED fmt"; }
cargo clippy --locked -p sim -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Checking\|Compiling\|Download" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED clippy; }
cargo test --locked -p worldd --lib -- decks 2>&1 | tail -4; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED tests; }
echo "result $X"
# the same tests without each mend: they must be red
python3 - <<'P'
p='crates/sim/src/routes/locked.rs'; s=open(p).read(); a='(sides.count(), s.open'; assert a in s; open(p,'w').write(s.replace(a,'(sides.count() * 0, s.open'))
p='crates/sim/src/unstick/mod.rs'; s=open(p).read(); a='for who in std::mem::take(&mut town.turned_back) {'; assert a in s; open(p,'w').write(s.replace(a,a+' if true { continue; }'))
p='crates/worldd/src/locks.rs'; s=open(p).read(); a='let doors = ends.iter().filter(|e| self.known.contains(e));'; assert a in s; open(p,'w').write(s.replace(a,'let doors = ends.iter().filter(|e| self.locks.0.contains_key(e));'))
P
echo "WITHOUT THE MENDS"
cargo test --locked -p worldd --lib -- decks::tests::locks 2>&1 | grep "^test \|test result\|^error" | tail -14
cargo test --locked -p worldd --test edit_served -- i11442 2>&1 | grep "^test \|test result\|panicked\|went round\|Got" -A2 | cut -c1-300 | tail -14
exit $X
