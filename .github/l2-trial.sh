cd v2; R=0
t() { "$@" 2>&1 | grep -v "Compiling\|Downloaded\|Checking\|^test .* ok$"; [ "${PIPESTATUS[0]}" = 0 ] || { R=1; echo "RED $*"; }; }
rustup show active-toolchain; rustup component add rustfmt clippy >/dev/null 2>&1 || true
cargo fmt; echo "PATCH-BEGIN"; git diff; echo "PATCH-END"
t cargo test -p worldd --lib -- decks buildsafe undo --test-threads=4
t cargo test -p sim --test edit_glide_landing --test edit_track_landing
t cargo test -p sim --lib -- walk::town
echo "result $R"; exit $R
