cd v2; R=0
t() { "$@" 2>&1 | grep -v "Compiling\|Downloaded\|Checking\|^test .* ok$"; [ "${PIPESTATUS[0]}" = 0 ] || { R=1; echo "RED $*"; }; }
t cargo fmt --check
t cargo test -p replica --lib -- fields wind_down kinds --test-threads=4
t cargo test -p sim --lib -- decks --test-threads=4
t cargo test -p worldd --lib -- decks undo buildsafe --test-threads=4
t cargo test -p worldd --test shaped_places
echo "result $R"; exit $R
