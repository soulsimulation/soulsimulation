cd v2; R=0
t() { "$@" 2>&1 | grep -v "Compiling\|Downloaded\|Checking\|^test .* ok$"; [ "${PIPESTATUS[0]}" = 0 ] || { R=1; echo "RED $*"; }; }
rustup component add rustfmt clippy >/dev/null 2>&1 || true
export V2_QUICK_BASE=98d1e98338
cargo fmt --all; git diff --stat -- . | tail -5; git diff -- . | head -80; git diff --quiet -- . || { R=1; echo 'RED fmt (mended here, the rest goes on)'; }
t tools/ci.sh quick
t cargo test -p worldd --lib -- decks buildsafe undo bodies answers setdown --test-threads=4
t cargo test -p sim --lib -- walk setdown decks borders edit::safety ground --test-threads=4
t cargo test -p replica --lib -- kinds fields --test-threads=4
t cargo test -p worldd --test shaped_places --test edit --test creator_geometry --test ordinary_geometry_commands --test resting_geometry --test own_entries_view
t cargo test -p sim --test edit_glide_landing --test edit_track_landing
t cargo test -p worldd --test resting_slots
t cargo test -p worldd --bin worldd -- body_classes_restart recovered
git show ea4c64f300:v2/crates/worldd/src/decks.rs > crates/worldd/src/decks.rs
cargo test -p worldd --lib -- a_start_leaves_open_what_shuts_in a_start_asks_nobody a_start_shuts_no_houses 2>&1 | grep -E "^test |test result|^error" | tee old.txt
if grep -q "what_shuts_in_and_nothing_else ... FAILED" old.txt && grep -q "opening_twice ... FAILED" old.txt; then echo "INFO with the code before, both are red, as they must be"; else R=1; echo "RED the tests pass with the code before"; fi
echo "result $R"; exit $R
