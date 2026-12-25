# bash card.sh bio|bombay|eden, on the farm, in the built checkout. Trial, not for main.
T=tools/look-proof/painted-ground/card.mjs
case "$1" in
bio) R=/data/gene/j10581/card-$$; mkdir -p $R; trap 'rm -rf '$R EXIT
  (cd apps/web && SIM_ASSETS_CDN_ENABLED=1 node node_modules/vite/bin/vite.js build --emptyOutDir --outDir $R/dist > $LOOKS_OUT/page.log 2>&1) || { tail -20 $LOOKS_OUT/page.log; exit 1; }
  node $T --dist $R/dist --out $LOOKS_OUT --visits off:full,off:phone,next:full --flight 'dark=579,-4,-296;135,35;400;20;90';;
bombay) node $T --template worlds/templates/mars-bombay-beach.json --bin $V2_BIN --pkg $V2_REPLICA_PKG --out $LOOKS_OUT --visits off:full,off:phone;;
eden) node $T --template worlds/templates/eden-2026.json --bin $V2_BIN --pkg $V2_REPLICA_PKG --out $LOOKS_OUT --flight 'lawn=-72,0,134;-90,35;400;20;90';;
esac
