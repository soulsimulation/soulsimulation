set -uo pipefail
cd v2; echo "== format"; cargo test -p worldd --locked --test edit_served -- shade_mug --nocapture 2>&1 | grep -aE "^shade-mug|named:|panicked|left:|right:|placed|refus|test result|^test |^error|^ +-->" | cut -c1-900 | head -80; exit 0
