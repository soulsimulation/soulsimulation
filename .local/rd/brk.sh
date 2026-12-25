#!/bin/bash
# brk.sh <case> [<case> ...]: the published engines, the page of this checkout, then each case on a world of its own
set -eo pipefail
ROOT=$PWD; T=$RUNNER_TEMP/rd; mkdir -p "$T"/{old,new,out}; export BRAIN_MODE=fake
for v in 2.48:old 2.49:new; do gh release download "kit-${v%:*}" -R soulsimulation/soulsimulation -p 'souls-kit-*.tar.gz' -D "$T/dl-${v#*:}"; tar xzf "$T/dl-${v#*:}"/souls-kit-*.tar.gz -C "$T/${v#*:}"; [ -d "$T/${v#*:}/bin" ] || { d=$(ls -d "$T/${v#*:}"/*/ | head -1); mv "$d"/* "$T/${v#*:}/"; }; ls "$T/${v#*:}" "$T/${v#*:}/bin/linux-x64" "$T/${v#*:}/lib" | tr '\n' ' '; echo; chmod +x "$T/${v#*:}"/bin/linux-x64/*; done
( cd "$T/soul"; npm ci --no-audit --no-fund 2>&1 | tail -1; SOULS_KIT=$(ls "$T"/dl-new/souls-kit-*.tar.gz) node tools/kit.mjs fetch | cut -c1-200 )
export SOUL_CLIENT_SRC=$T/soul/src
build() { export V2_BIN=$T/$1/bin/linux-x64 V2_REPLICA_PKG=$T/$1/lib; if [ ! -f "$T/web-$1/index.html" ]; then pnpm build 2>&1 | tail -2; [ -d v2/web/node_modules ] || npm ci --prefix v2/web --no-audit --no-fund 2>&1 | tail -1; (cd v2/web && npx vite build --logLevel warn 2>&1 | tail -3); cp -r v2/web/dist "$T/web-$1"; fi; export V2_WEB=$T/web-$1; }
for c in "$@"; do
  echo "######## $c"; unset ONEPIECE_THEN ONEPIECE_PKG
  case $c in old*) build old ;; onepiece) build new; export ONEPIECE_THEN=$T/new/bin/linux-x64 ONEPIECE_PKG=$T/new/lib V2_BIN=$T/old/bin/linux-x64 V2_REPLICA_PKG=$T/old/lib ;; *) build new ;; esac
  node --max-old-space-size=4000 .local/rd/brk.mjs "$c" "$T/out/$c" "$T/w-$c" 2>&1 | cut -c1-2900 || true
done
