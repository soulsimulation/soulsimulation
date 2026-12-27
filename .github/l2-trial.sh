R=$PWD; T=$R/v2/target; K=$RUNNER_TEMP/walk; mkdir -p $K; export CARGO_TARGET_DIR=$T
q() { "$@" > $K/q.log 2>&1 || { tail -60 $K/q.log; echo "RED $*"; exit 1; }; }
rustup target add wasm32-unknown-unknown >/dev/null 2>&1; cd v2
rustup component add rustfmt clippy >/dev/null 2>&1; if V2_QUICK_BASE=98d1e98338 tools/ci.sh quick > $K/quick.log 2>&1; then echo 'INFO the quick check is green'; else grep -v 'Compiling\|Checking' $K/quick.log | tail -40; echo 'RED quick (the walk goes on)'; fi
q cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld; q cargo build --release --locked -p assets --bin assets-check
q cargo install wasm-bindgen-cli --locked --root $T/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)"
q cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors; q $T/tools/bin/wasm-bindgen --target web --out-dir $T/wasm-load/pkg $T/wasm32-unknown-unknown/release/replica.wasm
q git clone -q https://github.com/soulsimulation/soul $K/soul; cd $K/soul; q git fetch -q origin trial/l2-h-left-open-6; q git checkout -q 90faa2532ac7b2efe85a4587c4f05486a8c02246; q npm ci --silent; q node tools/kit.mjs fetch; sed -i "s|'tools/entry/format.mjs', |'tools/entry/format.mjs', 'tools/entry/own-moves.mjs', 'content/own-moves.json', |" tools/carry.mjs; q node tools/carry.mjs --from $R
q node served/build.mjs --out $K/client --version 0.6.99 --pkg $T/wasm-load/pkg; cat kit.pin.json | grep '"version"'
cd $R; q git fetch -q --depth 1 origin fd82eb49c3b980eb9dc2f8b1d8097f08e51cc83b; q git worktree add -q $K/r200 fd82eb49c3b980eb9dc2f8b1d8097f08e51cc83b
cd $K; OLD_R=$K/r200 CI=1 PORT=7810 V2_BIN=$T/release V2_REPLICA_PKG=$T/wasm-load/pkg OLD_BIN=$K/soul/kit/bin/linux-x64 OLD_PKG=$K/soul/kit/lib CLIENT=$K/client timeout 2100 node $R/.github/l2-walk.mjs $R > $K/walk.log 2>&1; E=$?
grep "^INFO\|^status\|^OK\|^WRONG\|^walk\|^place\|^----\|^set\|WRONG$\|^all\|^define\|^undo\|^raise\|^remove\|^worldd: " $K/walk.log | cut -c1-900; echo "result $E"; exit $E
