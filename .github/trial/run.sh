#!/bin/bash
# TRIAL, never merged. PART: dir (directory and shared id), more later.
set -o pipefail
T() { echo "== $1 $(date -u +%T)"; }
bad=0
red() { echo "RED $1"; bad=1; }
cd v2
T fmt
cargo fmt --all || red fmt
git diff > "$RUNNER_TEMP/fmt.patch"
if [ -s "$RUNNER_TEMP/fmt.patch" ]; then echo "FMT-PATCH-BEGIN"; base64 -w 200 "$RUNNER_TEMP/fmt.patch"; echo "FMT-PATCH-END"; fi
case $PART in
  dir)
    T check
    cargo clippy -p replica -p directoryd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -150 || red clippy
    T tests
    cargo test -p replica --lib operator 2>&1 | tail -30 || red replica
    cargo test -p directoryd 2>&1 | grep -v "\.\.\. ok$" | tail -120 || red directoryd
    ;;
  gate)
    T check
    cargo clippy -p replica -p gatewayd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -200 || red clippy
    T tests
    cargo build -p assets --bin assets-check 2>&1 | tail -3
    cargo test -p gatewayd --test operator -- --nocapture 2>&1 | tail -60 || red operator
    cargo test -p gatewayd --lib 2>&1 | grep -v "\.\.\. ok$" | tail -80 || red lib
    for t in creator uploads kind_model gateway edits mailbox_put views; do
      cargo test -p gatewayd --test $t 2>&1 | grep -v "\.\.\. ok$" | tail -60 || red $t
    done
    ;;
  world)
    T check
    cargo clippy -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -200 || red clippy
    T tests
    cargo test -p replica --lib edit 2>&1 | grep -v "\.\.\. ok$" | tail -30 || red replica
    cargo test -p worldd --lib buildsafe 2>&1 | grep -v "\.\.\. ok$" | tail -30 || red buildsafe
    cargo test -p worldd --test edit_served operator -- --nocapture 2>&1 | tail -80 || red operator
    cargo test -p worldd --lib closed 2>&1 | grep -v "\.\.\. ok$" | tail -60 || red closed
    cargo test -p worldd --test edit 2>&1 | grep -v "\.\.\. ok$" | tail -60 || red edit
    for f in kept hidden_edit r17 g1e undo closed_ claim tied_to_hidden named_things an_upload_a_gone; do
      cargo test -p worldd --test edit_served $f 2>&1 | grep -v "\.\.\. ok$" | tail -60 || red $f
    done
    ;;
  undo)
    T check
    cargo clippy -p sim --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -150 || red clippy
    T tests
    cargo test -p sim --lib undo -- --nocapture 2>&1 | grep -v "\.\.\. ok$" | tail -150 || red undo
    T worldd
    cargo clippy -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -200 || red clippy-worldd
    cargo test -p worldd --lib undo 2>&1 | grep -v "\.\.\. ok$" | tail -60 || red said
    cargo test -p worldd --test edit_served operator -- --nocapture 2>&1 | tail -80 || red operator
    cargo test -p worldd --test edit_served undo 2>&1 | grep -v "\.\.\. ok$" | tail -80 || red served-undo
    cargo test -p worldd --test edit_served redo 2>&1 | grep -v "\.\.\. ok$" | tail -80 || red served-redo
    ;;
  rows)
    cargo test -p worldd --lib an_operator_ -- --nocapture 2>&1 | cut -c1-900 | tail -40 || red unit
    cargo clippy -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -100 || red clippy
    cargo test -p worldd --test edit_served operator -- --nocapture 2>&1 | cut -c1-900 | tail -60 || red operator
    cargo test -p worldd --lib closed 2>&1 | grep -v "\.\.\. ok$" | tail -40 || red closed
    ;;
  alone)
    # Part 2 as it stands on main, without the undo's branches.
    export CARGO_TARGET_DIR=$PWD/target
    git worktree add -q --detach "$RUNNER_TEMP/alone" 647854e40979e4a5d421e4eda6af8dbd60be5371 || red worktree
    cd "$RUNNER_TEMP/alone/v2"
    cargo clippy -p replica -p gatewayd -p worldd --all-targets -- -D warnings 2>&1 | grep -v "Compiling\|Checking\|Download" | tail -150 || red clippy
    cargo test -p worldd --test edit_served operator -- --nocapture 2>&1 | tail -80 || red operator
    ;;
  red)
    # Each row red without its repair.
    without() {
      python3 -I ../.github/trial/red.py "$1" || { red "$1: not taken out"; return; }
      T "without $1"
      shift
      if cargo test "$@" > "$RUNNER_TEMP/red.log" 2>&1; then red "still green: $*"; fi
      grep -E -A6 "^error|panicked" "$RUNNER_TEMP/red.log" | cut -c1-600 | head -30
      grep -q "^test result: FAILED" "$RUNNER_TEMP/red.log" || red "not a failed test: $*"
      git checkout -q -- crates
    }
    git add -A crates && git -c user.name=t -c user.email=t@example.invalid commit -qm fmt
    IN="-p worldd --test edit_served an_operator_neither"
    WAYS="-p worldd --test edit_served an_operator_lets_nobody"
    UNIT="-p worldd --lib an_operator_changes_who_may"
    for c in rowlink tie unlinked locks bodymoved bodyback bodykind bodyaway locknumbers bodyend hand entrywritten; do without $c $WAYS; done
    for c in rowlink tielink turned locks defined newkept unlinked bodymoved bodyback bodywhole bodyof held handout locknumbers bodyend hand entrywritten; do without $c $UNIT; done
    without written $WAYS
    without refusal $IN
    without edit $IN
    without claims $IN
    without undo $IN
    without tick -p worldd --lib an_operator_writes_nothing
    ;;
  group)
    python3 -I ../.github/trial/red.py group || red "not taken out"
    if cargo test -p worldd --lib an_operator_writes_nothing > "$RUNNER_TEMP/red.log" 2>&1; then red "still green"; fi
    grep -A3 "panicked\|^error" "$RUNNER_TEMP/red.log" | cut -c1-300 | head -20
    grep -q "^test result: FAILED" "$RUNNER_TEMP/red.log" || red "not a failed test"
    ;;
  second)
    # The first look taken out: what is written is judged all the same, and none of the ways gets through.
    git add -A crates && git -c user.name=t -c user.email=t@example.invalid commit -qm fmt
    python3 -I ../.github/trial/red.py firstlook || red "not taken out"
    git diff | head -80
    cargo test -p worldd --test edit_served an_operator_lets_nobody -- --nocapture 2>&1 | grep -E "^SAID|panicked|^  left|^ right|test result|^error" -A1 | cut -c1-300 | tail -90 || red second
    ;;
  back)
    OLDER_WORLDD=$(tools/older-worldd.sh "$(mktemp -d)") || red fetch
    export OLDER_WORLDD
    cargo test -p worldd --test edit_served goes_back_to_an_older -- --ignored --nocapture 2>&1 | tail -80 || red back
    ;;
  cut)
    # The way back to the engine of a commit of main, built in a folder of its own.
    git worktree add -q --detach "$RUNNER_TEMP/cut" "$CUT" || red worktree
    (cd "$RUNNER_TEMP/cut/v2" && CARGO_TARGET_DIR="$RUNNER_TEMP/cut-target" cargo build -p worldd --bin worldd 2>&1 | tail -3) || red "build $CUT"
    export OLDER_WORLDD="$RUNNER_TEMP/cut-target/debug/worldd"
    echo "older: $CUT"; sha256sum "$OLDER_WORLDD"
    cargo test -p worldd --test edit_served goes_back_to_an_older -- --ignored --nocapture 2>&1 | tail -60 || red back
    sha256sum target/debug/worldd
    ;;
  page)
    cd ..
    corepack enable
    pnpm install --frozen-lockfile --ignore-scripts 2>&1 | tail -5 || red install
    T types
    pnpm --filter @souls/web exec tsc --noEmit -p . 2>&1 | tail -40 || red types
    T tests
    node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/v2-engine/kept-edits.test.ts apps/web/src/v2-engine/creator-socket.test.ts \
      apps/web/src/v2-engine/creator-press.test.ts apps/web/src/v2-engine/edit-log.test.ts apps/web/src/god-ui/*.test.* apps/web/test/account-approval-lifecycle.test.mjs 2>&1 | tail -120 || red page
    node v2/tools/ops/runbook-check.mjs || red runbook
    node tools/changelog/compile.mjs --check || red changelog
    ;;
  client)
    T build
    cargo build -p directoryd -p gatewayd -p worldd -p testworld -p assets --bins 2>&1 | grep -v "Compiling\|Download" | tail -30 || red build
    git clone -q --depth 1 -b agent/operator-god https://github.com/soulsimulation/soul "$RUNNER_TEMP/soul" || red clone
    BIN=$PWD/target/debug
    cd "$RUNNER_TEMP/soul"
    npm ci --ignore-scripts 2>&1 | tail -3 || red packages
    node tools/kit.mjs fetch || red kit
    for p in directoryd gatewayd worldd testworld assets-check register-world; do cp "$BIN/$p" "kit/bin/linux-x64/$p" || red "copy $p"; done
    T tests
    BRAIN_MODE=fake node tools/test.mjs src/account/operator.world.test.mjs 2>&1 | tail -150 || red operator
    BRAIN_MODE=fake node tools/test.mjs src/creator/creator.test.mjs src/creator/forsake.test.mjs src/daemon/pray.test.mjs src/creator/held.world.test.mjs src/account/operator.test.mjs src/home/layout.test.mjs src/home/account.test.mjs 2>&1 | grep -v "^✔" | tail -80 || red creator
    ;;
  site)
    cd ..
    npm ci --ignore-scripts 2>&1 | tail -3
    node --test v2/tools/origin/*.test.mjs 2>&1 | tail -40 || red origin
    ;;
esac
T done; exit $bad
