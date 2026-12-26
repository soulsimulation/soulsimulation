#!/usr/bin/env bash
# Trial only, never merged.
set -uo pipefail
cd "$(dirname "$0")/../../v2"
bad=0
t() { echo "::group::$*"; "$@" || { bad=1; echo "FAILED: $*"; }; echo "::endgroup::"; }
case "$1" in
  lints)
    t cargo fmt --all --check
    t cargo clippy -p replica -p assets -p archive -p gatewayd -p worldd --all-targets --locked -- -D warnings
    t rustup target add wasm32-unknown-unknown
    t cargo clippy -p replica --target wasm32-unknown-unknown --locked -- -D warnings ;;
  gatewayd)
    t cargo test -p gatewayd --locked --lib uploads -- --nocapture
    t cargo test -p gatewayd --locked --test uploads --test kind_model -- --nocapture
    t cargo test -p assets --locked ;;
  archive)
    t cargo test -p replica --locked --lib history::uploads
    t cargo test -p archive --locked --test past_uploads -- --nocapture
    t cargo test -p archive --locked ;;
  worldd)
    t cargo test -p worldd --locked --bins past_uploads
    t cargo test -p worldd --locked --bins taken_to
    t cargo test -p worldd --locked --test edit_served an_upload_a_gone -- --nocapture ;;
  older)
    # The gateway of 0.199 (its tag, b417993e07) beside a list this change writes: it answers as if none were there.
    git fetch -q --depth 1 origin b417993e077bb71af95063ca97abe77b8c367a88
    git worktree add -q ../older FETCH_HEAD
    cat ../.github/trial/older_uploads.rs >> ../older/v2/crates/gatewayd/tests/uploads.rs
    cat ../.github/trial/older_kind_model.rs >> ../older/v2/crates/gatewayd/tests/kind_model.rs
    ln -s "$PWD/target" ../older/v2/target
    cd ../older/v2
    t cargo test -p gatewayd --locked --test uploads --test kind_model n54_ -- --nocapture ;;
esac
exit $bad
