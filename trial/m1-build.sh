# TRIAL, never merged (#10183): the engine programs of this commit, built on a Mac and kept for another one.
set -e; O=$FARM_DATA/$FARM_LANE; mkdir -p "$O"; T0=$(date +%s)
node v2/tools/dev/engine-build.mjs --env > "$O/env"; echo "built in $(( $(date +%s) - T0 )) s"
BIN=$(sed -n 's/^V2_BIN=//p' "$O/env") PKG=$(sed -n 's/^V2_REPLICA_PKG=//p' "$O/env")
rm -rf "$O/engine"; mkdir -p "$O/engine/bin" "$O/engine/lib"
for p in worldd gatewayd directoryd testworld assets-check register-world; do [ -x "$BIN/$p" ] && cp "$BIN/$p" "$O/engine/bin/" && strip -x "$O/engine/bin/$p" && codesign -s - -f "$O/engine/bin/$p" 2> /dev/null; done
cp "$PKG/replica.js" "$PKG/replica_bg.wasm" "$O/engine/lib/"; (cd "$O" && tar -czf engine.tgz engine && shasum -a 256 engine.tgz | cut -c1-64 > engine.sha256)
du -sh "$O/engine" "$O/engine.tgz" | sed 's|/.*/||'; ls "$O/engine/bin"
