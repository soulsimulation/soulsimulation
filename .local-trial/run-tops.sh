set -uo pipefail
R=$PWD; T=$R/.local-trial; O=$R/.local/old; mkdir -p $R/.local/f; rc=0
git fetch -q --depth 1 origin tag v0.197 && git worktree add -q $O v0.197 || exit 9
git -C $O log -1 --format=%H
S=v2/crates/worldd/tests/edit_served.rs
sed -i 's/let mut command = Command::new(env!("CARGO_BIN_EXE_worldd"));/let mut command = Command::new(worldd_bin());/' $S
[ "$(grep -c 'Command::new(worldd_bin())' $S)" = 2 ] || exit 9
cat $T/tops.rs >> $S
( cd v2 && cargo test --release --locked -p worldd --test edit_served --no-run 2>&1 | grep -E '^(error|warning: unused)|^ +-->|^ +\|' | head -60; exit ${PIPESTATUS[0]} ) || exit 8
# 0.197's own export of both worlds, and its program.
( cd $O && pnpm install --frozen-lockfile >/dev/null 2>&1; for t in "eden-2026 eden" "mars-two mars"; do set -- $t
  node v2/tools/import-eden/export/export.ts --template worlds/templates/$1.json --map content/worlds/$2/map.json --out $R/.local/f/$1.facts.json 2>&1 | tail -2 | cut -c1-300; done )
ls -la $R/.local/f
( cd $O/v2 && cargo build --release --locked -p worldd 2>&1 | tail -2 ) || exit 9
export OLD_WORLDD=$O/v2/target/release/worldd OLD_KINDS=$O/content/kinds
[ -x $OLD_WORLDD ] || { ls $O/v2/target/release | head; exit 9; }
# A library in which one kind that stands in Eden without boxes is given one: the start has to write it, or the check sees nothing.
cp -r content/kinds $R/.local/bare
node -e 'const fs=require("fs"),f=process.argv[1],e=JSON.parse(fs.readFileSync(f));const [w,h,d]=e.geometry.bounds_mm;e.geometry.solids_mm=[[0,0,w/2,d/2,0,0,h]];fs.writeFileSync(f,JSON.stringify(e))' $(find $R/.local/bare -name toolbox.json)
export BARE_KINDS=$R/.local/bare WORLDS=$R/.local/f/eden-2026.facts.json,$R/.local/f/mars-two.facts.json
cd v2
cargo test --release --locked -p worldd --test edit_served tops_ -- --ignored --nocapture --test-threads=1 2>&1 | grep -vE "^\s+(Compiling|Downloaded|Downloading)" | cut -c1-900 || rc=1
exit $rc
