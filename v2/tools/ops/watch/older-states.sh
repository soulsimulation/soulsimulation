#!/usr/bin/env bash
# The last step of each job of watch.yml that carries something between its runs in the Actions cache (#10050): deletes the
# older saved states, only when this run's was read back. Saving ends well even when it saved nothing, and with the older
# ones gone too the next run would start with nothing and not know it.
#
# Env: KEEP, this run's key (`<name>-state-<run id>`; the older ones begin with the same `<name>-state-`); BACK, `true` when a
# restore of exactly that key came back; GH_TOKEN and GH_REPO for `gh`.
set -eu
: "${KEEP:?}"
if [ "${BACK:-}" != true ]; then
  echo "::warning::what this run saved could not be read back ($KEEP): the older ones stay, and the next run goes on from the newest there is"
  exit 0
fi
gh cache list --key "${KEEP%-*}-" --limit 100 --json key --jq '.[].key' | while read -r key; do
  [ "$key" = "$KEEP" ] || gh cache delete "$key"
done
