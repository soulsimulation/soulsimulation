set -euo pipefail
R=$PWD; T=$R/v2/target; K=$RUNNER_TEMP/walk; O=$RUNNER_TEMP/out; mkdir -p $K $O/doors/bin $O/doors/pkg $O/base/bin $O/base/pkg; export CARGO_TARGET_DIR=$T
q() { "$@" > $K/q.log 2>&1 || { tail -60 $K/q.log; echo "RED $*"; exit 1; }; }
build() { ( cd v2; q cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld; q cargo build --release --locked -p assets --bin assets-check
  q cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors; q $T/tools/bin/wasm-bindgen --target web --out-dir $O/$1/pkg $T/wasm32-unknown-unknown/release/replica.wasm
  for b in worldd gatewayd directoryd register-world testworld assets-check; do cp $T/release/$b $O/$1/bin/; done ) || exit 1; echo "built $1"; }
rustup target add wasm32-unknown-unknown >/dev/null 2>&1
q cargo install wasm-bindgen-cli --locked --root $T/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' v2/Cargo.lock)"
build doors
q git clone -q https://github.com/soulsimulation/soul $K/soul; cd $K/soul; q git checkout -q b946b4a59f933e07f384c9928cb43a1e2b047273; q npm ci --silent; q node tools/kit.mjs fetch; for f in $(grep -o "^export const CARRIED = .*" tools/carry.mjs | grep -o "'[^']*'" | tr -d "'"); do [ -e $R/$f ] || { echo "INFO not in the engine: $f"; sed -i "s|'$f', ||" tools/carry.mjs; }; done; q node tools/carry.mjs --from $R
q node served/build.mjs --out $K/client --version 0.6.99 --pkg $O/doors/pkg; cp -r $K/client $O/client
export PATH="$(bash $R/.github/scripts/install-caddy.sh):$PATH"; cd $K; E=0; CI=1 PORT=7810 V2_BIN=$O/doors/bin V2_REPLICA_PKG=$O/doors/pkg CLIENT=$K/client timeout 1500 node $R/.github/l2-walk.mjs $R > $K/walk.log 2>&1 || E=$?
grep "^INFO\|^OK\|^WRONG\|^walk\|^ids\|^bodies\|^all\|WRONG$" $K/walk.log | cut -c1-900; cp $K/walk.log $O/walk.log; grep -q "did not start" $K/walk.log && { echo "WALKLOG"; tail -60 $K/walk.log | cut -c1-600; }; echo "result $E"
exit $E
