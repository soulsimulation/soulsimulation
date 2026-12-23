set -uo pipefail
cd v2
show() { grep -vE "^\s*(Compiling|Downloaded|Downloading) |^start-up" | grep -E "^test |test result|panicked|^error|no line|kept as|kinds:|refused|mismatch|served-|^worldd|header|left:|right:|the build said|rehearsal" -A3 | cut -c1-900 | head -90; }
echo "== with the copy"
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture i9758 made_from_a_template 2>&1 | show
echo "== without world.kinds in the copy"
python3 - <<'PY'
p='crates/supervisor/src/deploy.rs'; s=open(p).read(); a='for name in FOLDER.into_iter().chain(SUPPORT) {'
assert s.count(a)==1; open(p,'w').write(s.replace(a,'for name in FOLDER.into_iter().chain(SUPPORT).filter(|n| *n != "world.kinds") {'))
PY
cargo test -p worldd --release --locked --no-fail-fast --test serve -- --nocapture i9758 2>&1 | show
echo "== clippy"
git checkout -q -- crates/supervisor
cargo clippy -p worldd --test serve --locked -- -D warnings 2>&1 | grep -vE "^\s*(Compiling|Checking|Downloaded|Downloading) " | tail -n 30 | cut -c1-300
exit 0
