R=$PWD; T=$R/v2/target; K=$RUNNER_TEMP/walk; O=$RUNNER_TEMP/out; mkdir -p $K $O/doors/bin $O/doors/pkg $O/base/bin $O/base/pkg; export CARGO_TARGET_DIR=$T
q() { "$@" > $K/q.log 2>&1 || { tail -60 $K/q.log; echo "RED $*"; exit 1; }; }
build() { ( cd v2; q cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld; q cargo build --release --locked -p assets --bin assets-check
  q cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors; q $T/tools/bin/wasm-bindgen --target web --out-dir $O/$1/pkg $T/wasm32-unknown-unknown/release/replica.wasm
  for b in register-world worldd gatewayd directoryd testworld assets-check; do cp $T/release/$b $O/$1/bin/; done ) || exit 1; echo "built $1"; }
rustup target add wasm32-unknown-unknown >/dev/null 2>&1
q cargo install wasm-bindgen-cli --locked --root $T/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' v2/Cargo.lock)"
build doors
ls -la $O/doors/bin $O/doors/pkg; echo "result 0"
