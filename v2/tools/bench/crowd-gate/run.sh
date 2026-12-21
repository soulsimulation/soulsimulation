#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../../.."
sed -i 's/cargo test -p worldd /cargo test --no-fail-fast -p worldd /' tools/ci.sh
bash tools/ci.sh "${TEST_LEG#* }"
