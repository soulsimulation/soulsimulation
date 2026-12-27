#!/bin/bash
# TRIAL, never merged.
set -uo pipefail
cd v2
export RUSTFLAGS="${RUSTFLAGS:-}"
a=0
t() { echo "::group::$*"; "$@" 2>&1 | tee -a /tmp/said.txt; [ ${PIPESTATUS[0]} = 0 ] || { a=1; echo "RED $*"; }; echo "::endgroup::"; }
case "$PART" in
  ring) t cargo test -p sim --lib courses:: -- --nocapture; t cargo test -p worldd --test stage_restart -- --nocapture --test-threads 2; t cargo test -p sim --lib forms::; t cargo test -p replica --lib; t cargo clippy -p sim -p worldd --all-targets -- -D warnings; cargo fmt --all; git diff | sed "s/^/FMT /"; git diff --quiet || { a=1; echo "RED format"; } ;;
  rules) t cargo test -p replica --tests; t cargo test -p sim --lib; cd ..; npm i -g pnpm@10 >/dev/null 2>&1; t pnpm install --frozen-lockfile; t pnpm --filter @souls/form-rules test; t node --test --test-concurrency=2 tools/entry/*.test.mjs; t pnpm --filter ./packages/conformance test; t pnpm --filter ./packages/world-compiler test ;;
  quick) t bash tools/ci.sh quick; t cargo fmt --all; git diff | head -3000 | sed 's/^/FMT /'; git diff --quiet || { a=1; echo 'RED format'; }; t cargo clippy -p worldd -p sim --all-targets -- -D warnings ;;
  acts) t env WORLDD_TEST_MAP=1 cargo test -p worldd --test acts same_moment -- --nocapture ;;
  acts-all) t cargo test -p worldd --test acts ;;
  glide) t cargo test -p sim --lib; t cargo test -p sim --tests; for f in slots/mod.rs forms/mod.rs; do git show 67f10a499f:v2/crates/sim/src/$f > crates/sim/src/$f; done; echo '== red before'; cargo test -p sim --lib i11089 2>&1 | grep -a '^test \|panicked\|µs\|^error' ;;
  edge) t cargo test -p sim --lib; t cargo test -p sim --tests; t cargo test -p worldd --test fed_alignment ;;
  edgetwo) t cargo test -p sim --test mover last_of_a_top; t cargo test -p sim --lib i11089 -- --nocapture; t cargo test -p sim --test mover; t cargo clippy -p sim --all-targets -- -D warnings; t cargo fmt --all -- --check ;;
  height) t cargo test -p sim --lib ;;
  counts) t env WORLDD_TEST_MAP=1 cargo test -p worldd --test acts counts -- --nocapture ;;
  own) t cargo test -p worldd --lib buildsafe ;;
  near) t cargo test -p sim --lib search_for_ground -- --nocapture; t cargo test -p sim --test mars_kitchen --test shores ;;
  lines) t cargo test -p sim --lib courses::lines; t cargo test -p sim --lib slots::; t cargo test -p worldd --lib entries_upgrade; t cargo test -p worldd --bin worldd entries_upgrade; t cargo test -p worldd --lib lines:: -- --nocapture; t cargo test -p worldd --lib away::; t cargo test -p worldd --test edit_served i10926 -- --nocapture; t cargo test -p worldd --test edit_served line ;;
  lib) t cargo test -p worldd --lib; t cargo test -p worldd --bin worldd entries_upgrade; t cargo test -p replica --lib ;;
  said) t cargo test -p sim --lib said:: -- --nocapture; t cargo test -p sim --test said -- --nocapture; t cargo test -p worldd --lib clock_end; t cargo test -p worldd --bin worldd stopped; t cargo test -p worldd --test stopped --test watchdog --test audit_print ;;
  sim) t cargo test -p sim --lib; t cargo test -p replica --lib schedule ;;
  red) A=crates/worldd/src/answers.rs; perl -0pi -e 's/self\.away\.begins\(from\)/self.away.begins(now.min(from))/' $A; git diff $A; cargo test --no-fail-fast -p worldd --test edit_served i10926; cargo test --no-fail-fast -p worldd --test together i10926; true ;;
  gone) export RUST_BACKTRACE=1; t cargo test -p worldd --test together t8_ -- --nocapture; t cargo test -p worldd --test together i10926 -- --nocapture; t cargo test -p worldd --test acts away; t cargo test -p worldd --test acts gone; t cargo test -p worldd --test edit_served i10926 -- --nocapture; t cargo test -p worldd --lib away; t cargo test -p worldd --test restart_owed; t cargo test -p worldd --test landing_stranger; t cargo test -p worldd --test edit_served ;;
  seats) export RUST_BACKTRACE=1; t cargo test -p sim --tests; t cargo test -p worldd --test edit_served ;;
  driven) export RUST_BACKTRACE=1; t cargo test -p worldd --test driven ;;
  many) A=crates/worldd/src/away.rs; for n in 4 1000; do sed -i "s/^pub const EACH_TICK: usize = .*/pub const EACH_TICK: usize = $n;/" $A; grep "const EACH_TICK" $A; t cargo test --release -p worldd --test edit_served i10926_measure -- --ignored --nocapture; done ;;
  why) export RUST_BACKTRACE=1; t cargo test -p worldd --test edit_served i10926_a_driver_gone -- --nocapture ;;
  served) t cargo test -p worldd --test edit_served -- ${FILTER:-i10418} --nocapture ;;
  bytes) M=aa2d04f5c5ef8550a109a47fec0536a33a1b4c29; git fetch -q --depth 1 origin $M; F=crates/worldd/tests/edit_served/lines.rs; git show $M:content/kinds/vehicles/open_bus.json > ../content/kinds/vehicles/open_bus.json
    cp $F /tmp/lines.new; cat ../.github/trial/bytes.txt >> $F; for k in 1 2; do t cargo test -p worldd --test edit_served trial_bytes -- --nocapture; grep -a "^BYTES" /tmp/said.txt > /tmp/new$k; : > /tmp/said.txt; done
    git rm -rq --cached crates; rm -rf crates; git checkout -q $M -- crates; cat ../.github/trial/bytes.txt >> $F; for k in 1 2; do t cargo test -p worldd --test edit_served trial_bytes -- --nocapture; grep -a "^BYTES" /tmp/said.txt > /tmp/old$k; : > /tmp/said.txt; done
    wc -l /tmp/new1 /tmp/new2 /tmp/old1 /tmp/old2; sha256sum /tmp/new1 /tmp/new2 /tmp/old1 /tmp/old2; for w in alone ridden; do for f in new1 new2 old1 old2; do echo "$w $f $(grep -a "BYTES $w" /tmp/$f | sha256sum)"; done; done; tail -2 /tmp/old1 | cut -c1-300
    [ -s /tmp/old1 ] && cmp <(grep -a "BYTES alone" /tmp/old1) <(grep -a "BYTES alone" /tmp/new1) || { a=1; echo "RED not the same bytes"; } ;;
  ringpage) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; t pnpm install --frozen-lockfile; t node --test --test-concurrency=2 tools/client-eval/search-facts.test.mjs; t node --test apps/web/src/v2-engine/take-rides.test.ts apps/web/src/v2-engine/course-samples.test.ts apps/web/src/v2-engine/bridge.test.ts apps/web/src/v2-engine/history*.test.ts packages/world-compiler/scripts/family-index.test.mjs; t pnpm typecheck; t node --test apps/web/vite.test.ts ;;
  node) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; t pnpm install --frozen-lockfile; t node --test apps/web/src/v2-engine/take-bodies.test.ts apps/web/src/v2-engine/world-state.test.ts packages/world-compiler/scripts/family-index.test.mjs tools/entry/vehicle.test.mjs tools/template-clear/car-way.test.mjs tools/template-clear/pier.test.mjs; t pnpm typecheck; t node tools/worlds/bombay-beach/build.mjs; git diff --quiet -- worlds || { a=1; echo 'RED template is not what build.mjs makes'; } ;;
  far) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; t pnpm install --frozen-lockfile; t pnpm typecheck; node tools/assets/pull.mjs --set web,runtime --quiet; t node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/far-road.test.ts apps/web/src/gen-mesh/scenery.test.ts apps/web/src/gen-mesh/scenery-phone.test.ts apps/web/src/gen-mesh/roads*.test.ts ;;
  pics) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; export BRAIN_MODE=fake LATE_OUT=/tmp/late CARGO_BUILD_JOBS=4; mkdir -p $LATE_OUT; PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH; t pnpm install --frozen-lockfile
    t node tools/assets/pull.mjs --set web,runtime --quiet; node v2/tools/dev/engine-build.mjs --env > /tmp/engine.env 2> /tmp/engine.log || { tail -40 /tmp/engine.log; a=1; }; cat /tmp/engine.env; set -a; . /tmp/engine.env; set +a; export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
    t pnpm build; t npm ci --prefix v2/web --no-audit --no-fund; (cd v2/web; V2_REPLICA_PKG=$V2_REPLICA_PKG npx vite build --logLevel warn) || { echo "RED page"; a=1; }; (cd apps/web; pnpm exec playwright install --with-deps chromium 2>&1 | tail -3); 
    B=$(git merge-base HEAD origin/main); F=apps/web/src/gen-mesh; cp .github/trial/fars.test.ts $F/fars-trial.ts
    fars() { node --import=./tools/test-harness/web-loader.mjs $F/fars-trial.ts 2>&1 | grep "^FAR\|rror" | tee /tmp/late/fars-$1.txt; }
    fars new; t timeout 2400 node .github/trial/pics.mjs new; cp $F/scenery.mesh.ts /tmp/new.mesh.ts; git show $B:$F/scenery.mesh.ts > $F/scenery.mesh.ts; fars old; t pnpm build; t timeout 2400 node .github/trial/pics.mjs old; diff /tmp/late/fars-old.txt /tmp/late/fars-new.txt && echo "FARS all the same" ;;
  wheel) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; export BRAIN_MODE=fake LATE_OUT=/tmp/late CARGO_BUILD_JOBS=4; mkdir -p $LATE_OUT; PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH; t pnpm install --frozen-lockfile
    t node tools/assets/pull.mjs --set web,runtime --quiet; node v2/tools/dev/engine-build.mjs --env > /tmp/engine.env 2> /tmp/engine.log || { tail -40 /tmp/engine.log; a=1; }; cat /tmp/engine.env; set -a; . /tmp/engine.env; set +a; export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
    t pnpm build; t npm ci --prefix v2/web --no-audit --no-fund; (cd v2/web; V2_REPLICA_PKG=$V2_REPLICA_PKG npx vite build --logLevel warn) || { echo "RED page"; a=1; }; (cd apps/web; pnpm exec playwright install --with-deps chromium 2>&1 | tail -3)
    git clone -q --branch agent/bus-driver https://github.com/soulsimulation/soul /tmp/soul
    (cd /tmp/soul && git rev-parse HEAD && npm install --no-audit --no-fund >/dev/null && node tools/kit.mjs fetch | tail -1 && node tools/test.mjs src/check/aboard.test.mjs src/drive/drive.test.mjs) || { a=1; echo 'RED client tests'; }
    SOUL_CLIENT_SRC=/tmp/soul/src t timeout 1500 node .github/trial/wheel.mjs bus --no-film ;;
  parked) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; export BRAIN_MODE=fake LATE_OUT=/tmp/late CARGO_BUILD_JOBS=4; mkdir -p $LATE_OUT; PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH; t pnpm install --frozen-lockfile
    t node tools/assets/pull.mjs --set web,runtime --quiet; node v2/tools/dev/engine-build.mjs --env > /tmp/engine.env 2> /tmp/engine.log || { tail -40 /tmp/engine.log; a=1; }; cat /tmp/engine.env; set -a; . /tmp/engine.env; set +a; export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
    t pnpm build; t npm ci --prefix v2/web --no-audit --no-fund; (cd v2/web; V2_REPLICA_PKG=$V2_REPLICA_PKG npx vite build --logLevel warn) || { echo "RED page"; a=1; }; (cd apps/web; pnpm exec playwright install --with-deps chromium 2>&1 | tail -3); t timeout 1500 node .github/trial/parked.mjs bus ;;
  pause) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; export BRAIN_MODE=fake LATE_OUT=/tmp/late CARGO_BUILD_JOBS=4; mkdir -p $LATE_OUT; PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH; t pnpm install --frozen-lockfile
    t node tools/assets/pull.mjs --set web,runtime --quiet; node v2/tools/dev/engine-build.mjs --env > /tmp/engine.env 2> /tmp/engine.log || { tail -40 /tmp/engine.log; a=1; }; cat /tmp/engine.env; set -a; . /tmp/engine.env; set +a; export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
    t pnpm build; t npm ci --prefix v2/web --no-audit --no-fund; (cd v2/web; V2_REPLICA_PKG=$V2_REPLICA_PKG npx vite build --logLevel warn) || { echo "RED page"; a=1; }; (cd apps/web; pnpm exec playwright install --with-deps chromium 2>&1 | tail -3); [ -n "${V2_BIN:-}" ] || { echo "RED no programs"; exit 1; }; export REAL_WORLDD=$V2_BIN/worldd; mkdir -p /tmp/bin; ln -sf "$V2_BIN"/* /tmp/bin/; rm /tmp/bin/worldd; cp .github/trial/frozen-worldd.sh /tmp/bin/worldd; chmod +x /tmp/bin/worldd; (cd v2 && cargo fmt --all --check) || { a=1; echo "RED format"; }; t pnpm typecheck; t node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/goes-on.test.ts apps/web/src/v2-engine/stream-health.test.ts apps/web/src/viewer-arrival.test.ts; V2_BIN=/tmp/bin t timeout 1500 node .github/trial/pause.mjs ;;
  latebus) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; export BRAIN_MODE=fake LATE_OUT=/tmp/late CARGO_BUILD_JOBS=4; mkdir -p $LATE_OUT; PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH; t pnpm install --frozen-lockfile
    t node tools/assets/pull.mjs --set web,runtime --quiet; node v2/tools/dev/engine-build.mjs --env > /tmp/engine.env 2> /tmp/engine.log || { tail -40 /tmp/engine.log; a=1; }; cat /tmp/engine.env; set -a; . /tmp/engine.env; set +a; export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
    t pnpm build; t npm ci --prefix v2/web --no-audit --no-fund; (cd v2/web; V2_REPLICA_PKG=$V2_REPLICA_PKG npx vite build --logLevel warn) || { echo "RED page"; a=1; }; (cd apps/web; pnpm exec playwright install --with-deps chromium 2>&1 | tail -3); t timeout 1500 node .github/trial/latebus.mjs bus ;;
  late) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; export BRAIN_MODE=fake LATE_OUT=/tmp/late CARGO_BUILD_JOBS=4; mkdir -p $LATE_OUT; PATH="$(bash .github/scripts/install-caddy.sh):$PATH"; export PATH; t pnpm install --frozen-lockfile
    t node tools/assets/pull.mjs --set web,runtime --quiet; node v2/tools/dev/engine-build.mjs --env > /tmp/engine.env 2> /tmp/engine.log || { tail -40 /tmp/engine.log; a=1; }; cat /tmp/engine.env; set -a; . /tmp/engine.env; set +a; export SOULS_REPLICA_PKG=$V2_REPLICA_PKG
    t pnpm build; t npm ci --prefix v2/web --no-audit --no-fund; (cd v2/web; V2_REPLICA_PKG=$V2_REPLICA_PKG npx vite build --logLevel warn) || { echo "RED page"; a=1; }; (cd apps/web; pnpm exec playwright install --with-deps chromium 2>&1 | tail -3); t timeout 1500 node .github/trial/late.mjs ;;
  look) cd ..; npm i -g pnpm@10 >/dev/null 2>&1; t pnpm install --frozen-lockfile; t pnpm typecheck; node tools/assets/pull.mjs --set web,runtime --quiet; t node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/*.test.ts apps/web/vite.test.ts ;;
  leg-*) t env V2_LEG="${PART#leg-}" bash tools/ci.sh "${PART#leg-}" ;;
  *) t cargo test -p worldd --test "$PART" ;;
esac
grep -a "^test .*FAILED\|panicked\|^error\|^test result" /tmp/said.txt | head -80
echo "TRIAL $PART result $a"; [ $a = 0 ]
