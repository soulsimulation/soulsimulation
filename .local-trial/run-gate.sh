set -uo pipefail
node --test --test-reporter=tap --test-concurrency=1 v2/tools/walk-gate/walk-gate.test.mjs 2>&1 | grep -E "^(not )?ok|: unreachable|WORSE|^# (pass|fail|skipped)" | cut -c1-400
exit ${PIPESTATUS[0]}
