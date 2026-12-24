set -uo pipefail
cd v2; cargo fmt --all --check && echo "FORMAT OK"; cargo test -p sim --locked --lib -- setdown 2>&1 | grep -E "test result|FAILED|^error"; exit 0
