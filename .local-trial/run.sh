set -uo pipefail
cd v2; echo "== format"; cargo test -p worldd --locked --test edit_served -- shade_a_take_by --nocapture 2>&1 | grep -aE "^SHADE|Soul 5|panicked|left:|right:|test result|^test |^error|^ +-->" | cut -c1-1200 | head -60; exit 0
