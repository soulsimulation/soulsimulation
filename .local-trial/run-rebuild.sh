set -uo pipefail
R=$PWD; F=$R/.local/import-eden; mkdir -p $F; M=$RUNNER_TEMP/base
nproc; grep -m1 "model name" /proc/cpuinfo
git fetch -q --depth=1 origin 10fababee78f72d1855154392daa9ec28df85ac4 && git worktree add -q --detach $M 10fababee78f72d1855154392daa9ec28df85ac4 || exit 1
(cd $M && pnpm install --frozen-lockfile >/dev/null && mkdir -p .local/import-eden && node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json | cut -c1-260) || exit 1
node v2/tools/import-eden/export/export.ts --map content/worlds/eden/map.json | cut -c1-260
cp $F/eden-2026.facts.json $F/new.json; cp $M/.local/import-eden/eden-2026.facts.json $F/main.json
sha256sum $F/new.json $F/main.json | cut -c1-90
cd v2; cargo test --release --locked -p sim --test rebuild --no-run 2>&1 | tail -1
for i in $(seq 1 12); do for w in main new; do
  cp $F/$w.json $F/eden-2026.facts.json
  o=$(cargo test --release --locked -p sim --test rebuild eden_an_edit -- --ignored --nocapture 2>&1)
  echo "$i $w | $(echo "$o" | grep -E 'built whole in' | head -1) | $(echo "$o" | grep '#3276 Eden' | sed 's/; touched.*rebuilt/; rebuilt/') | $(echo "$o" | grep 'test result')"
done; done
