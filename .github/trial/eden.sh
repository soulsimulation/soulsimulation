#!/bin/bash
# eden.sh: Eden served by this checkout's engine; one Soul drives an open car three times to each of five places, and to each spot named
set -uo pipefail
R=$(cd "$(dirname "$0")/../.." && pwd); T=$R/.github/trial; cd $R; export BRAIN_MODE=fake; umask 077
npm i -g pnpm@10 >/dev/null 2>&1; pnpm install --frozen-lockfile --ignore-scripts > /tmp/pnpm.log 2>&1 || { tail -20 /tmp/pnpm.log; exit 1; }
PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH
env -u CI SOULS_ENGINE_BUILDS=/tmp/engines node v2/tools/dev/engine-build.mjs --env > /tmp/env.txt 2>/tmp/env.err || { tail -30 /tmp/env.err; exit 1; }
export $(grep -E '^V2_(BIN|REPLICA_PKG)=' /tmp/env.txt)
export SOUL_CLIENT_SRC=$(node -e 'import("'$R'/tools/playtest/arena/new-engine/seat.mjs").then(async (m) => console.log((await m.seatClient()).src))' | tail -1); echo "client $(basename $(dirname $SOUL_CLIENT_SRC))"; ls $SOUL_CLIENT_SRC | head -3
D=/tmp/late/eden; mkdir -p $D
node $T/world2.mjs $D 8897 > $D/up.log 2>&1 & W=$!
for i in $(seq 1 600); do grep -q '^ready' $D/up.log && break; kill -0 $W 2>/dev/null || break; sleep 1; done; tail -3 $D/up.log
node $T/seat.mjs $D ada 2>&1 | tail -1 | cut -c1-300
K=$($D/souls/ada/soul find place-eden-market-kiosks | tail -1 | grep -oE '"id":"[0-9a-f]+' | head -1 | cut -d'"' -f4); echo "ground $K"
bash $T/god.sh $D place eden:open_car --in $K-1 --at 60,0 --title RedCar | tail -1 | cut -c1-400
timeout 3600 python3 $T/drive.py $D ${PART#eden} | tee /tmp/late/drives.txt
touch $D/stop; sleep 5; grep -i "slow\|late\|tick" $D/run.log | tail -20 | cut -c1-300
cp $D/run.log /tmp/late/ 2>/dev/null; rm -rf $D
grep -q "ROUND 3 place-social-eden-dining" /tmp/late/drives.txt
