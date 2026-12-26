cd v2; R=0
t() { "$@" 2>&1 | grep -v "Compiling\|Downloaded\|Checking\|^test .* ok$"; [ "${PIPESTATUS[0]}" = 0 ] || { R=1; echo "RED $*"; }; }
rustup component add rustfmt clippy >/dev/null 2>&1 || true
export V2_QUICK_BASE=$(git merge-base HEAD~1 60d747b7435ccacdd20389722ab2d971bc2e9bac)
t tools/ci.sh quick
t cargo test -p worldd --lib -- decks buildsafe undo bodies answers --test-threads=4
t cargo test -p sim --lib -- walk::town decks ground --test-threads=4
t cargo test -p replica --lib -- fields kinds --test-threads=4
t cargo test -p worldd --test shaped_places
t cargo test -p sim --test edit_glide_landing --test edit_track_landing
echo "result $R"; exit $R
