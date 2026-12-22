#!/usr/bin/env bash
# Local package for this test only. Do not publish, sign or tag it.
set -euo pipefail
umask 077
export BRAIN_MODE=fake
unset SOULS_KIT SOULS_REPLICA_PKG
cd "${STAGE_CLIENT:?}"
test "$(git rev-parse HEAD)" = "${STAGE_CLIENT_REVISION:?}"
test "$(git rev-parse HEAD^{tree})" = df6de934d5baab6c04810d962c8ad30fdab6e323
test -z "$(git status --porcelain --untracked-files=no)"
test ! -e .local/rack-client
test ! -e kit
mkdir -p .local
step=install
trap 'echo "Client preparation failed at $step" >&2' ERR
npm ci --ignore-scripts --no-audit --no-fund >.local/client-install.log 2>&1
step=kit
node tools/kit.mjs fetch >.local/client-kit.log 2>&1
step=verification
node --input-type=module >.local/client-verify.log 2>&1 <<'JS'
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {pin,current,verify} from './tools/kit.mjs';
const hash=file=>createHash('sha256').update(readFileSync(file)).digest('hex');
assert.equal(pin().version,'2.47');
assert.equal(pin().sha256,'83ffb1c4c51b6d2a9bb6a183dcf0af4faf4d92308ecd77bec882c5535295b279');
assert.equal(hash('.cache/souls-kit-2.47.tar.gz'),pin().sha256);
assert.equal(hash('kit/kit.json'),'ba978ae21c3549c8c25f9940588def64a2e27b91909a7a3cabdaca3a8fd2fb6c');
assert.equal(current().version,'2.47');
assert.equal(current().protocol,2);
assert.equal(current().files.length,580);
assert.deepEqual(verify(),[]);
JS
node tools/carry.mjs check >.local/client-carried.log 2>&1
step=package
node tools/release.mjs build --version 0.6.36 --commit "$STAGE_CLIENT_REVISION" --out .local/rack-client >.local/client-package.log 2>&1
test -z "$(git status --porcelain --untracked-files=no)"
echo 'Client package built locally from the verified kit'
