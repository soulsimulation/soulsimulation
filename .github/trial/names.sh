#!/usr/bin/env bash
# The kind-name check of v2/tools/ci.sh alone (its other steps have their own lines here).
set -uo pipefail
source <(sed -n '/^ENGINE_OWN=/p; /^library_kinds() {/,/^}/p; /^kind_names() {/,/^}/p' tools/ci.sh)
kind_names
