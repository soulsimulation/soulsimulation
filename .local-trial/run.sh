set -uo pipefail
F='^test |test result|FAILED|panicked|refused|^error|left:|right:|^warning: unused|the build said|kept as|served-fork|no line of'
git fetch -q --deepen 30 origin
git config user.name t; git config user.email t@example.invalid
HERE=$(git rev-parse HEAD)
cd v2
echo "== clippy"
cargo clippy -p supervisor -p ops --all-targets --locked -- -D warnings 2>&1 | grep -vE "Compiling|Checking|Download" | tail -n 40 | cut -c1-400
echo "== supervisor, mended"
cargo test -p supervisor --release --locked --no-fail-fast 2>&1 | grep -E "test result|FAILED|panicked|^error" -A5 | cut -c1-1500 | head -80
cargo test -p supervisor --release --locked --lib i9726 compacted 2>&1 | grep -E "^test " | cut -c1-300
cargo test -p supervisor --release --locked --lib compacted 2>&1 | grep -E "^test " | cut -c1-300
echo "== the fork, mended"
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture i9726 made_from_a_template 2>&1 | grep -E "$F" -A4 | cut -c1-1200 | head -80
echo "== both on main's code"
MAIN=$(git log --format=%H --grep 'two proofs (#9726)' -n 1); echo "main's code with the first proofs: $MAIN"
git checkout -q "$MAIN" -- .
git show "$HERE:v2/crates/worldd/tests/serve.rs" > crates/worldd/tests/serve.rs
git show "$HERE:v2/crates/supervisor/src/deploy.rs" > /tmp/mended.rs
python3 - <<'PY'
m=open('/tmp/mended.rs').read(); p='crates/supervisor/src/deploy.rs'; s=open(p).read()
end='    /// #9486: a switch back to a build'
a=m[m.index('    /// Writes the log in `state` on to'):m.index(end)]
i=a.index('    /// #9726: the records of a world whose log'); j=a.index('    /// #9726: after a fault')
a=a[:i]+a[j:]
k=s.index('    /// Writes a log of records `..n`'); s=s[:k]+a+s[s.index(end):]
open(p,'w').write(s)
PY
git diff --stat HEAD -- crates tools | tail -n 8
grep -n "let wrote = " crates/supervisor/src/deploy.rs
cargo test -p supervisor --release --locked --no-fail-fast --lib i9726 -- --nocapture 2>&1 | grep -E "$F" -A6 | cut -c1-1800 | head -60
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture i9726_a_fork 2>&1 | grep -E "$F" -A6 | cut -c1-1500 | head -60
exit 0
