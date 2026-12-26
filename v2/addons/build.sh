#!/usr/bin/env bash
# Builds an add-on's rule to the module beside it: v2/addons/build.sh evening-rain [<another file>]. The one way it is
# built: `rule.rs` alone, v2's own compiler, nothing of anybody else's. So the same source is the same module, byte for
# byte, which handing one in asks (#10896). The stack is 16 KiB, so that the module's memory fits a rule's limit.
set -euo pipefail
cd "$(dirname "$0")/$1"
name=${1//-/_}
rustc --edition 2024 --crate-type cdylib --crate-name "$name" --target wasm32-unknown-unknown -C opt-level=s \
  -C lto=fat -C panic=abort -C codegen-units=1 -C strip=symbols -C link-arg=-zstack-size=16384 \
  -o "${2:-$name.wasm}" rule.rs
wc -c "${2:-$name.wasm}"
