#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../../.."
case ${TEST_LEG#* } in
  carry) cargo test -p worldd --test carry_served -- --test-threads 2 ;;
  sheet) cargo test -p worldd --test edit_served -- --test-threads 2 deck two_bays teardown creator_bay rest:: carry_round member_frame member_part ;;
  order) cargo test -p worldd --test edit_served -- --ignored --nocapture variant_1_ ;;
  late) cargo test -p worldd --test edit_served -- --ignored --nocapture variant_2_ ;;
  far) cargo test -p worldd --test edit_served -- --ignored --nocapture variant_3_ ;;
esac
