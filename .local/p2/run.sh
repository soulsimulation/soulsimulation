#!/bin/bash
# run.sh undo|back: everything a run needs beside the build, then the run
set -eo pipefail; ROOT=$PWD; O=$RUNNER_TEMP/p2; N=$ROOT/.local/p2; export ROOT BRAIN_MODE=fake V2_BIN=$O/bin V2_REPLICA_PKG=$O/pkg V2_WEB=$ROOT/v2/web/dist WEB=$ROOT/v2/web/dist
mkdir -p "$O/kit"; node tools/kit/pack.mjs pack --version 2.99 --commit "$(git rev-parse HEAD)" --platform linux-x64 --bin "$O/bin" --pkg "$O/pkg" --out "$O/kit" | tail -2 | cut -c1-300
( cd "$O/client-new"; SOULS_KIT=$(ls "$O"/kit/souls-kit-*.tar.gz) node tools/kit.mjs fetch | cut -c1-200; want=$(sed -n 's/.*"zod": "\(.*\)".*/\1/p' package.json); mkdir -p node_modules; ln -sfn "$(ls -d "$ROOT"/node_modules/.pnpm/zod@"$want"/node_modules/zod | head -1)" node_modules/zod )
FACTS=$O/mars-two.facts.json EXT=$O/ext.json SOUL_CLIENT_SRC=$O/client-new/src node --max-old-space-size=5000 "$N/people.mjs" "$1" "$N/r"
