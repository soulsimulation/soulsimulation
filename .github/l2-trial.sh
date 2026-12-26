R=$PWD; T=$R/v2/target; K=$RUNNER_TEMP/walk; mkdir -p $K; export CARGO_TARGET_DIR=$T
q() { "$@" > $K/q.log 2>&1 || { tail -60 $K/q.log; echo "RED $*"; exit 1; }; }
rustup target add wasm32-unknown-unknown >/dev/null 2>&1; cd v2
q cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld; q cargo build --release --locked -p assets --bin assets-check
q cargo install wasm-bindgen-cli --locked --root $T/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)"
q cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors; q $T/tools/bin/wasm-bindgen --target web --out-dir $T/wasm-load/pkg $T/wasm32-unknown-unknown/release/replica.wasm
q git clone -q https://github.com/soulsimulation/soul $K/soul; cd $K/soul; q git checkout -q 391ac9d5c510a06fce980736bcf4bc39cecbe072; q npm ci --silent; q node tools/kit.mjs fetch; sed -i "s|'tools/entry/format.mjs', |'tools/entry/format.mjs', 'tools/entry/own-moves.mjs', 'content/own-moves.json', |" tools/carry.mjs; q node tools/carry.mjs --from $R
q node served/build.mjs --out $K/client --version 0.6.99 --pkg $T/wasm-load/pkg; cat kit.pin.json | grep '"version"'
cd $K; E=0; export CI=1 V2_BIN=$T/release V2_REPLICA_PKG=$T/wasm-load/pkg OLD_BIN=$K/soul/kit/bin/linux-x64 OLD_PKG=$K/soul/kit/lib
said() { grep "^OK\|^WRONG\|^walk\|^place\|^----\|WRONG$\|^all of\|^undo\|^raise\|^remove" $1 | cut -c1-700; }
CLIENT=$K/client PORT=7810 timeout 1200 node $R/.github/l2-walk.mjs $R $K/world > $K/walk.log 2>&1 || E=1; said $K/walk.log
cd $K/soul; q git fetch -q origin trial/l2-h-bend; q git checkout -q -f d6197137f3342cbe75a691cae43a987fc2bb11ee; sed -i "s|'tools/entry/format.mjs', |'tools/entry/format.mjs', 'tools/entry/own-moves.mjs', 'content/own-moves.json', |" tools/carry.mjs; q node tools/carry.mjs --from $R; q node served/build.mjs --out $K/client2 --version 0.6.98 --pkg $T/wasm-load/pkg
cd $K; CLIENT=$K/client2 PORT=7820 timeout 1200 node $R/.github/l2-walk2.mjs $R $K/world2 > $K/walk2.log 2>&1 || E=1; said $K/walk2.log
[ $E = 0 ] || { tail -30 $K/walk.log; tail -40 $K/walk2.log; }
echo "result $E"; exit $E
