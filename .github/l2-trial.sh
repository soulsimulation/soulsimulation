R=$PWD; T=$R/v2/target; K=$RUNNER_TEMP/walk; mkdir -p $K; export CARGO_TARGET_DIR=$T
q() { "$@" > $K/q.log 2>&1 || { tail -60 $K/q.log; echo "RED $*"; exit 1; }; }
rustup target add wasm32-unknown-unknown >/dev/null 2>&1; cd v2
q cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld; q cargo build --release --locked -p assets --bin assets-check
q cargo install wasm-bindgen-cli --locked --root $T/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)"
q cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors; q $T/tools/bin/wasm-bindgen --target web --out-dir $T/wasm-load/pkg $T/wasm32-unknown-unknown/release/replica.wasm
q git clone -q https://github.com/soulsimulation/soul $K/soul; cd $K/soul; q git checkout -q a992785550df05a1ff664753a46fe398e2697725; q npm ci --silent; q node tools/kit.mjs fetch; sed -i "s|'tools/entry/format.mjs', |'tools/entry/format.mjs', 'tools/entry/own-moves.mjs', 'content/own-moves.json', |" tools/carry.mjs; q node tools/carry.mjs --from $R
q node served/build.mjs --out $K/client --version 0.6.99 --pkg $T/wasm-load/pkg; cat kit.pin.json | grep '"version"'
cd $K; CI=1 PORT=7810 V2_BIN=$T/release V2_REPLICA_PKG=$T/wasm-load/pkg OLD_BIN=$K/soul/kit/bin/linux-x64 OLD_PKG=$K/soul/kit/lib CLIENT=$K/client timeout 1500 node $R/.github/l2-walk.mjs $R > $K/walk.log 2>&1; E=$?
grep "^status\|^OK\|^WRONG\|^walk\|^place\|^----\|^set\|WRONG$\|^all\|^define\|^undo\|^raise\|^remove\|^worldd: " $K/walk.log | cut -c1-900; echo "result $E"; exit $E
