# god.sh <world dir> <words...>: the creator's client of this trial world; pairs at first use
umask 077; D=$1; shift; H=$D/god; mkdir -p $H/.souls $H/tmp
CLI=$SOUL_CLIENT_SRC/creator/souls-god.mjs
soul() { (cd $H; env -i PATH=$PATH HOME=$H TMPDIR=$H/tmp SOULS_HOME=$H/.souls SOULS_REPLICA_PKG=$V2_REPLICA_PKG BRAIN_MODE=fake node $CLI "$@"); }
if [ ! -e $H/paired ]; then
  U=$(node -p "require('$D/world.json').page"); O=$(node -p "new URL('$U').origin")
  (timeout 100 node -e 0; cd $H; env -i PATH=$PATH HOME=$H TMPDIR=$H/tmp SOULS_HOME=$H/.souls SOULS_REPLICA_PKG=$V2_REPLICA_PKG BRAIN_MODE=fake timeout 100 node $CLI pair $U --creator creator-$(cat $D/creator) > $H/pair.out 2>&1) &
  for i in $(seq 1 40); do C=$(grep -oE 'code=[A-Z0-9-]*|"code":"[A-Z0-9-]*"' $H/pair.out 2>/dev/null | head -1 | sed -E 's/code=|"code":"|"//g'); [ -n "$C" ] && break; sleep 1; done
  curl -s -X POST -H 'content-type: application/json' -d "{\"code\":\"$C\",\"confirm\":true,\"test_person\":\"Ada\"}" $O/v1/pair/approve | cut -c1-120; echo
  sleep 5; soul start | tail -1 | cut -c1-160; touch $H/paired; for t in $(seq 1 15); do soul status | tail -1 | grep -q '"connected":true' && break; sleep 2; done
fi
[ $# = 0 ] || soul "$@"
