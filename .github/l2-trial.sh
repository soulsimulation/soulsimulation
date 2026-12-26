cd v2; R=0
t() { "$@" 2>&1 | grep -v "Compiling\|Downloaded\|Checking\|^test .* ok$"; [ "${PIPESTATUS[0]}" = 0 ] || { R=1; echo "RED $*"; }; }
rustup component add rustfmt clippy >/dev/null 2>&1 || true
export V2_QUICK_BASE=e0b49d67c571da8e106633d41f34393cf4963291
t tools/ci.sh quick
t cargo test -p worldd --lib -- decks buildsafe undo bodies answers --test-threads=4
t cargo test -p sim --lib -- walk::town decks --test-threads=4
t cargo test -p sim --test edit_glide_landing --test edit_track_landing
echo "result $R"; exit $R
