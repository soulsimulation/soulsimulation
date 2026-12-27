R=$PWD; T=$R/v2/target; K=$RUNNER_TEMP/walk; O=$RUNNER_TEMP/out; mkdir -p $K $O/doors/bin $O/doors/pkg $O/base/bin $O/base/pkg; export CARGO_TARGET_DIR=$T
q() { "$@" > $K/q.log 2>&1 || { tail -60 $K/q.log; echo "RED $*"; exit 1; }; }
build() { ( cd v2; q cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld; q cargo build --release --locked -p assets --bin assets-check
  q cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors; q $T/tools/bin/wasm-bindgen --target web --out-dir $O/$1/pkg $T/wasm32-unknown-unknown/release/replica.wasm
  for b in worldd gatewayd directoryd testworld assets-check; do cp $T/release/$b $O/$1/bin/; done ) || exit 1; echo "built $1"; }
rustup target add wasm32-unknown-unknown >/dev/null 2>&1
q cargo install wasm-bindgen-cli --locked --root $T/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' v2/Cargo.lock)"
build doors
q git clone -q https://github.com/soulsimulation/soul $K/soul; cd $K/soul; q git checkout -q 90faa2532ac7b2efe85a4587c4f05486a8c02246; q npm ci --silent; q node tools/kit.mjs fetch; sed -i "s|'tools/entry/format.mjs', |'tools/entry/format.mjs', 'tools/entry/own-moves.mjs', 'content/own-moves.json', |" tools/carry.mjs; q node tools/carry.mjs --from $R
q node served/build.mjs --out $K/client --version 0.6.99 --pkg $O/doors/pkg; cp -r $K/client $O/client
cd $K; E=0; CI=1 PORT=7810 V2_BIN=$O/doors/bin V2_REPLICA_PKG=$O/doors/pkg CLIENT=$K/client timeout 1500 node $R/.github/l2-walk.mjs $R > $K/walk.log 2>&1 || E=$?
grep "^INFO\|^OK\|^WRONG\|^walk\|^ids\|^bodies\|^all\|WRONG$" $K/walk.log | cut -c1-900; cp $K/walk.log $O/walk.log; echo "result $E"
A=$K/a; q git -C $R fetch -q --depth 1 origin 44083712be21b64881694ef4a7d808104d77d2bb; q git -C $R worktree add -q $A 44083712be21b64881694ef4a7d808104d77d2bb; cd $A; build base
exit $E
