# run.sh <stage>...: the stages of the proof, one after the other. O: a folder outside any checkout; OLD: the checkout of 0.197.
set -o pipefail; ROOT=$PWD; N=$ROOT/.local/n6; mkdir -p $N/w $O/log $O/page; echo '<!doctype html><title>n6</title>' > $O/page/index.html; export ROOT BRAIN_MODE=fake; T() { echo "== $1 $(date +%T)"; }
new() { env V2_BIN=$O/new/bin V2_REPLICA_PKG=$O/new/pkg V2_WEB=$O/page WEB=$O/page SOUL_CLIENT_SRC=$O/client-new/src node --max-old-space-size=5000 "$@"; }
old() { env V2_BIN=$O/old/bin V2_REPLICA_PKG=$O/old/pkg V2_WEB=$O/page WEB=$O/page SOUL_CLIENT_SRC=$O/client-old/src node --max-old-space-size=5000 "$@"; }
# What a client carries of the world side (its kit) is packed here from each engine's own build; nothing is fetched.
kit() { T "kit $1"; ( set -e; mkdir -p $O/kit-$1; cd $2
  node tools/kit/pack.mjs pack --version $3 --commit "$(git rev-parse HEAD)" --platform linux-x64 --bin $O/$1/bin --pkg $O/$1/pkg --out $O/kit-$1 | tail -2 | cut -c1-300
  cd $O/client-$1; SOULS_KIT=$(ls $O/kit-$1/souls-kit-*.tar.gz) node tools/kit.mjs fetch | cut -c1-200; want=$(sed -n 's/.*"zod": "\(.*\)".*/\1/p' package.json)
  z=$(ls -d $ROOT/node_modules/.pnpm/zod@$want/node_modules/zod | head -1); mkdir -p node_modules; ln -sfn "$z" node_modules/zod ) || { echo "no kit for $1"; exit 1; }; }
kit new $ROOT 2.99 || exit 1; kit old $OLD 2.48 || exit 1
T ext; for t in mars-two mars-bombay-beach; do node v2/tools/import-eden/export/export.ts --template worlds/templates/$t.json --map content/worlds/mars/map.json --out $O/$t.facts.json | cut -c1-200 || exit 1; done
( cd $OLD && node v2/tools/import-eden/export/export.ts --template worlds/templates/mars-two.json --map content/worlds/mars/map.json --out $O/mars-two-197.facts.json | cut -c1-200 ) || exit 1
node v2/tools/import-eden/export/about.ts --template worlds/templates/mars-bombay-beach.json --world dev --out $O/about.json | cut -c1-200
new $N/export-of.mjs $O/mars-two.facts.json small | cut -c1-300 || exit 1; new $N/export-of.mjs $O/mars-bombay-beach.facts.json large | cut -c1-300 || exit 1
node tools/worlds/extend/extend.mjs make --name bombay-beach --from $N/w/small.world.json --to $N/w/large.world.json --about $O/about.json --without eden:cafe_terrace/eden:chair --without eden:ground_paint/eden:floor --out $O/ext.json || exit 1
bad=0; for s in "$@"; do T $s; free -m | sed -n 2p
  if [ $s = old ]; then FACTS=$O/mars-two-197.facts.json CHECKOUT=$OLD old $N/proof.mjs old $O/w 2>&1 | tee $O/log/$s.log; else EXT=$O/ext.json new $N/proof.mjs $s $O/w 2>&1 | tee $O/log/$s.log; fi
  r=$?; [ $r = 0 ] || { bad=1; case $s in old|turn) break;; esac; }; done
T end; grep -h "WRONG\|ENDS\|wrong$" $O/log/*.log | cut -c1-600; echo "PROOF bad=$bad"; exit $bad
