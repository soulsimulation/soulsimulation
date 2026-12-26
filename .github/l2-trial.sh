R=$PWD; T=$R/v2/target; K=$RUNNER_TEMP/walk; mkdir -p $K; export CARGO_TARGET_DIR=$T
q() { "$@" > $K/q.log 2>&1 || { tail -60 $K/q.log; echo "RED $*"; exit 1; }; }
rustup target add wasm32-unknown-unknown >/dev/null 2>&1; cd v2
q cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld; q cargo build --release --locked -p assets --bin assets-check
q cargo install wasm-bindgen-cli --locked --root $T/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)"
q cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors; q $T/tools/bin/wasm-bindgen --target web --out-dir $T/wasm-load/pkg $T/wasm32-unknown-unknown/release/replica.wasm
q git clone -q https://github.com/soulsimulation/soul $K/soul; cd $K/soul; q git fetch -q origin trial/l2-h-bend-2; q git checkout -q 9d7c3a3e5789b84149d16828c0463ee212d0d027; q npm ci --silent; q node tools/kit.mjs fetch; E=0; node tools/test.mjs src/pair/entries.test.mjs src/pair/release-kinds.test.mjs src/creator/terrain/land-ops.test.mjs src/soul/clean.test.mjs > $K/ctest.log 2>&1 || E=1; grep '^ℹ [pf]a\|^✖\|walks a bridge' $K/ctest.log; sed -i "s|'tools/entry/format.mjs', |'tools/entry/format.mjs', 'tools/entry/own-moves.mjs', 'content/own-moves.json', |" tools/carry.mjs; q node tools/carry.mjs --from $R
q node served/build.mjs --out $K/client2 --version 0.6.98 --pkg $T/wasm-load/pkg
cd $R; q git fetch -q --depth 1 origin fd82eb49c3b980eb9dc2f8b1d8097f08e51cc83b; q git worktree add -q $K/r200 fd82eb49c3b980eb9dc2f8b1d8097f08e51cc83b; ln -s $R/node_modules $K/r200/node_modules 2>/dev/null || true
cd $K; export OLD_R=$K/r200 CI=1 V2_BIN=$T/release V2_REPLICA_PKG=$T/wasm-load/pkg OLD_BIN=$K/soul/kit/bin/linux-x64 OLD_PKG=$K/soul/kit/lib
CLIENT=$K/client2 PORT=7820 timeout 1200 node $R/.github/l2-walk.mjs $R $K/world2 > $K/walk2.log 2>&1 || E=1
grep "^OK\|^WRONG\|^walk\|^place\|^----\|WRONG$\|^all of\|^undo\|^trail" $K/walk2.log | cut -c1-2600
[ $E = 0 ] || tail -40 $K/walk2.log
echo "result $E"; exit $E
