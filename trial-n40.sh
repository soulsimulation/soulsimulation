# An older released client in a world the new programs make.
set -uo pipefail
new=$PWD; export CARGO_INCREMENTAL=0
bins() { # <checkout> <target> <to>
  (cd "$1/v2" && export CARGO_TARGET_DIR=$2 && cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld && cargo build --release --locked -p assets --bin assets-check &&
   cargo install wasm-bindgen-cli --locked --root "$new/v2/target/tools" --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)" &&
   cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors &&
   "$new/v2/target/tools/bin/wasm-bindgen" --target web --out-dir "$3/pkg" "$2/wasm32-unknown-unknown/release/replica.wasm") || return 1
  mkdir -p "$3/bin" && for b in worldd gatewayd directoryd testworld assets-check; do cp "$2/release/$b" "$3/bin/" || return 1; done
}
rustup target add wasm32-unknown-unknown
bins "$new" "$new/v2/target" "$RUNNER_TEMP/new" || exit 1
sha256sum "$RUNNER_TEMP"/new/bin/worldd
PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH
mkdir -p /tmp/co
# The client soul.game hands out today, in the pin's place.
node -e "const fs=require('fs'),f='v2/client/release.json',p=JSON.parse(fs.readFileSync(f)),o=p.supported.find((x)=>x.version==='0.6.35');Object.assign(p,o);fs.writeFileSync(f,JSON.stringify(p,null,2)+'\\n')"
timeout 1800 node client-made.mjs "$new" "$RUNNER_TEMP/new/bin" "$RUNNER_TEMP/new/pkg" "$new" - - /tmp/co; c=$?
cp -r /tmp/co/made-released/logs "$RUNNER_TEMP/kept/logs"; exit $c
