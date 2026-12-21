#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../../.."
case ${TEST_LEG#* } in
  edit) cargo test -p worldd --test edit_served -- --test-threads 2 --nocapture i8500 i9152 member_wait member_part ;;
  carry) cargo test -p worldd --test carry_served -- --test-threads 2 --nocapture i8500 i9144 raise_ ;;
  control) sed -i 's/let found = match ra.r == ra.goal() {/let found = match ra.r == ra.goal() || true {/' crates/worldd/src/engine/raise.rs
    git diff --stat; cargo test -p worldd --test carry_served -- --test-threads 2 i8500; cargo test -p worldd --test edit_served -- --test-threads 2 i8500 ;;
esac
