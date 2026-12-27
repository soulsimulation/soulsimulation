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
echo "result $R"; exit $R
