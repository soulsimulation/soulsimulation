export CARGO_TARGET_DIR=$PWD/v2/target; cd v2; H=$(git rev-parse HEAD~1)
X=0; t() { cargo test --locked "$@" 2>&1 | grep -v "Compiling\|Download\|^$\|\.\.\. ok\|\.\.\. ignored\|^running 0\|0 passed; 0 failed\|^worldd:" | tail -70 || true; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo "RED $*"; }; }
set +e; rustup component add rustfmt clippy > /dev/null 2>&1; cargo fmt; git diff > /tmp/fmt.patch; echo "FMT-PATCH"; cat /tmp/fmt.patch | head -300; echo "FMT-END"
t -p worldd --lib -- passing gateways --test-threads 3
echo "first $X"
cargo clippy --locked -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Checking\|Compiling\|Download" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { X=1; echo RED clippy; }
t -p worldd --test acts -- door_swing --test-threads 3
t -p worldd --lib -- decks undo buildsafe swing acts bodies --test-threads 3
OLD=5f8efd38366fd4fb9345e73965add1c0790dbd1b; cd ..; git fetch -q --depth 1 origin $OLD || echo "no old"; cd v2; F="crates/worldd/src/passing.rs crates/worldd/src/acts.rs crates/worldd/src/bodies.rs crates/worldd/src/swing.rs"
red() { echo "== red before: the tests of now on the source of $1"; git stash list > /dev/null; git checkout -q $1 -- $F
 python3 - "$1" <<'Q'
import sys
f='crates/worldd/src/passing.rs'; s=open(f).read(); a="    /// Shuts each door that stands open in passing"; assert s.count(a)==1
if 'fn held(&self)' not in s: s=s.replace(a,"    #[cfg(test)]\n    pub(crate) fn held(&self) -> usize {\n        self.leaves.len()\n    }\n\n"+a); open(f,'w').write(s); t='crates/worldd/src/decks/tests/passing.rs'; u=open(t).read(); u=u.replace("p.tick(world, &mut self.t, &self.r, now)","p.tick(world, &mut self.t, &self.r.controller, now)").replace("&Runner::new(TICK), now + TICK","&Runner::new(TICK).controller, now + TICK"); open(t,'w').write(u)
Q
 cargo test --locked -p worldd --lib -- decks::tests::passing --test-threads 3 2>&1 | grep "^test \|test result\|^error" | sed 's/^/REDBEFORE /'; [ -z "$2" ] || cargo test --locked -p worldd --test acts -- door_swing::i11383 --test-threads 3 2>&1 | grep "^test \|test result\|^error" | sed 's/^/REDBEFORE /'; git checkout -q HEAD -- .; }
red $OLD acts; git fetch -q --depth 1 origin ad117005ef42ff8391f4411dc61f3c9702cbeb61; red ad117005ef42ff8391f4411dc61f3c9702cbeb61
echo "result $X"; exit $X
