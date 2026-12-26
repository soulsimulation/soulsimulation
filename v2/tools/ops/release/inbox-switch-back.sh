#!/usr/bin/env bash
# The kept inbox over a switch back (#9515), run before a release. A release that is taken back puts the last release's
# gateway on an inbox folder this build has written, and the next release puts this build's on what that one left. Here
# both are whole programs on one folder, before one real world: this build's gateway, then the last release's, then this
# one again, with words said all the while. It passes when the last release's starts and gives the Soul what was kept,
# and this one has every word at the end, each once and none that was read
# (v2/crates/worldd/tests/words_over_restart.rs, i9515_the_last_releases_gateway_and_this_one_share_an_inbox).
#
#   bash v2/tools/ops/release/inbox-switch-back.sh [<the last release: a tag or a commit>]
#
#   Without one: the newest release tag (v0.*, as tools/world-launcher/deploy/ship/release-pin.mjs has it).
#   OLD_GATEWAYD=<a gatewayd program> takes that one and builds none.
#
# Needs this repository with that tag, and cargo. Local only: it makes its own world in the temporary folder and writes
# in <repo>/.local/inbox-switch-back. Exit 0 and the last line "inbox-switch-back: passed" when it passes.
set -euo pipefail
root=$(cd "$(dirname "$0")" && git rev-parse --show-toplevel)
out=$root/.local/inbox-switch-back
target=${CARGO_TARGET_DIR:-$root/v2/target}
die() {
  echo "inbox-switch-back: $*" >&2
  exit 2
}
unset CARGO_BUILD_BUILD_DIR
mkdir -p "$out"
if [ -z "${OLD_GATEWAYD:-}" ]; then
  last=${1:-$(git -C "$root" for-each-ref --count=1 --sort=-version:refname --format='%(refname:short)' 'refs/tags/v0.*')}
  [ -n "$last" ] || die "no release tag here: name the last release"
  sha=$(git -C "$root" rev-parse --verify --quiet "$last^{commit}") || die "no such release here: $last"
  OLD_GATEWAYD=$out/gatewayd-$sha
  if [ ! -x "$OLD_GATEWAYD" ]; then
    echo "building the gateway of $last ($sha)"
    rm -rf "$out/source" "$out/target"
    mkdir -p "$out/source"
    git -C "$root" archive "$sha" | tar -x -C "$out/source"
    # In a build folder of its own: in one that this build has used, cargo takes its parts for the older source's.
    (cd "$out/source/v2" && CARGO_TARGET_DIR=$out/target cargo build -p gatewayd --bin gatewayd --locked)
    cp "$out/target/debug/gatewayd" "$OLD_GATEWAYD"
    rm -rf "$out/source" "$out/target"
  fi
fi
[ -x "$OLD_GATEWAYD" ] || die "not a program: $OLD_GATEWAYD"
echo "building this one's"
cd "$root/v2"
CARGO_TARGET_DIR=$target cargo build -p gatewayd --bin gatewayd --locked
cp "$target/debug/gatewayd" "$out/gatewayd-this"
cmp -s "$OLD_GATEWAYD" "$out/gatewayd-this" && die "both gateways are the same program"
export OLD_GATEWAYD NEW_GATEWAYD=$out/gatewayd-this
CARGO_TARGET_DIR=$target cargo test -p worldd --locked --test words_over_restart -- --ignored --exact --nocapture \
  i9515_the_last_releases_gateway_and_this_one_share_an_inbox | tee "$out/said"
# Without a test of that name cargo ends well too.
grep -q '^test result: ok\. 1 passed;' "$out/said" || die "the test did not run"
echo "inbox-switch-back: passed"
