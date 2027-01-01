#!/usr/bin/env bash
# Builds an add-on's rule to the module beside it: v2/addons/build.sh evening-rain [<another file>]. The one way it is
# built: `rule.rs` alone, v2's own compiler, nothing of anybody else's. So the same source is the same module, byte for
# byte, which handing one in asks (#10896). The stack is 16 KiB, so that the module's memory fits a rule's limit.
set -euo pipefail
cd "$(dirname "$0")/$1"
name=${1//-/_}
out=${2:-$name.wasm}
built=$(mktemp -d "${TMPDIR:-/tmp}/addon.XXXXXX") # by its name: without one, a Mac takes a folder that a sandbox keeps shut
trap 'rm -rf "$built"' EXIT
rustc --edition 2024 --crate-type cdylib --crate-name "$name" --target wasm32-unknown-unknown -C opt-level=s \
  -C lto=fat -C panic=abort -C codegen-units=1 -C strip=symbols -C link-arg=-zstack-size=16384 \
  --emit=link="$built/module" --emit=dep-info="$built/read" rule.rs
# The compiler's own list of what it read. A reader reads rule.rs, so nothing may come from elsewhere: another file
# (include!, include_str!, mod) or the environment (env!).
read=$(grep -E '^# env-dep:|:$' "$built/read" | sort -u)
if [ "$read" != rule.rs: ]; then
  echo "v2/addons/$1/rule.rs takes in more than itself (another file, or the environment). An add-on is its rule.rs alone: no module is built." >&2
  exit 1
fi
chmod 644 "$built/module" # a module is no program of this computer: handed in, it is a file like rule.rs
mv "$built/module" "$out"
wc -c "$out"
