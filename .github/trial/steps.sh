case "$1" in
  core)
    say sim-lib cargo test -p sim --lib --locked --no-fail-fast -- courses --nocapture
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- driven carrier ;;
  beside)
    T="cargo test --release -p sim --lib --locked --no-fail-fast -- driven::tests::it_drives_on --nocapture"
    say beside-mended $T
    git show 884d435364:v2/crates/sim/src/courses/driven/seek.rs > crates/sim/src/courses/driven/seek.rs
    python3 - <<'PY'
p='crates/sim/src/courses/driven/seek.rs'; s=open(p).read()
a='    fn none(&self, near: Option<Xz>) -> Found {\n'
assert s.count(a)==1
open(p,'w').write(s.replace(a,'    #[cfg(test)]\n    pub(super) fn asked(&self) -> usize {\n        self.asked\n    }\n\n'+a))
PY
    cargo test --release -p sim --lib --locked --no-run || { echo "TRIAL beside-unmended does not build"; bad=1; }
    if $T; then echo "TRIAL beside-unmended is GREEN: the test proves nothing"; bad=1; else echo "TRIAL beside-unmended is red, as it has to be"; fi
    git checkout -q HEAD -- crates/sim/src/courses/driven/seek.rs ;;
  held) say lines-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- i4932 --nocapture --test-threads=4 ;;
  wheels)
    cd ..
    say wheels node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/rolling.test.ts
    say typecheck pnpm typecheck ;;
  kit)
    cd ..
    say build node packages/world-compiler/src/core-kit/authoring/build.mjs
    git diff --stat
    echo "KIT-PATCH-BEGIN"; git diff packages | gzip -9 | base64 -w 150; echo "KIT-PATCH-END" ;;
  prove)
    cd ..
    pnpm --filter ./apps/web exec playwright install --with-deps chromium >/dev/null 2>&1
    say prove node tools/entry/prove.mjs vehicles ;;
  kits)
    cd ..
    say entry-tests node --test tools/entry/*.test.mjs
    say form-rules pnpm --filter ./packages/form-rules test
    say wheels node --test apps/web/src/gen-mesh/rolling.test.ts
    say page node --test --test-concurrency=4 'apps/web/src/v2-engine/**/*.test.ts' 'apps/web/src/gen-mesh/*.test.ts' 'mars/viewer/app/engine-view/*.test.ts' apps/web/vite.test.ts
    say typecheck pnpm typecheck
    say compiler pnpm --filter ./packages/world-compiler test ;;
  acts)
    say acts cargo test -p worldd --locked --no-fail-fast --test acts
    say eden cargo test -p worldd --locked --no-fail-fast --test eden
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- acts driven lines carrier
    say host cargo test -p replica --locked --no-fail-fast ;;
  red) say landing cargo test -p worldd --test landing_stranger --locked --no-fail-fast -- i4932 --nocapture --test-threads=2 ;;
  compile) say arch node tools/arch/check.mjs
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- driven carrier lines --nocapture ;;
  check) say worldd-check cargo check -p worldd --all-targets --locked ;;
  clippy) say clippy cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings ;;
  wasm) say wasm-check cargo clippy -p replica --target wasm32-unknown-unknown --locked -- -D warnings ;;
  lines)
    say lines-lib cargo test -p worldd --lib --locked --no-fail-fast -- lines
    say lines-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- lines i10182 i4932_whoever --nocapture --test-threads=4 ;;
  new)
    say landing cargo test -p worldd --test landing_stranger --locked --no-fail-fast -- i9369 i9568 i4932 --nocapture --test-threads=4
    say edit-served cargo test -p worldd --test edit_served --locked --no-fail-fast -- i4932 --nocapture --test-threads=2 ;;
  way) say sim-lib cargo test -p sim --lib --locked --no-fail-fast ;;
  ride) say worldd-driven cargo test -p worldd --test driven --locked --no-fail-fast -- --nocapture --test-threads=5 ;;
  sits)
    gunzip -c ../.github/trial/town.facts.json.gz > "${RUNNER_TEMP:-target}/town.facts.json"
    TOWN_FACTS="$(cd "${RUNNER_TEMP:-target}" && pwd)/town.facts.json" say sits cargo test --release -p worldd --lib --locked -- what_those_who_sit --ignored --nocapture ;;
  cost) say sim-release cargo test --release -p sim --lib --locked -- courses::driven --nocapture --test-threads=1 ;;
  same)
    say sim-lib cargo test -p sim --lib --locked --no-fail-fast -- courses::rides courses::punts courses::tests setdown slots links ground
    say worldd-lib cargo test -p worldd --lib --locked --no-fail-fast -- course carrier steer driven
    say sim-courses cargo test -p sim --locked --no-fail-fast --test courses --test schedules --test balloon_trip --test punt_boarding
    say worldd-balloon cargo test -p worldd --locked --no-fail-fast --test balloon_land --test stage_restart --test climb_restart --test eden
    say replica cargo test -p replica --locked --no-fail-fast ;;
esac
