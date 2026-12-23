set -uo pipefail
cd v2
# Trial only: the case goes into the module that keeps the room, whose parts it reads.
cat ../.local-trial/every_kind.rs >> crates/worldd/tests/edit_served/named_things.rs
cargo test -p worldd --locked --test edit_served -- --nocapture --test-threads=4 every_kind 2>&1 | grep -E "^test |^EVERY|test result|panicked|^error|^ +-->|placed|seed:" | cut -c1-500
exit ${PIPESTATUS[0]}
