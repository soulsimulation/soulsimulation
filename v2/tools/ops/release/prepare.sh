#!/usr/bin/env bash
# The release job's packages and page folder (#6367): release-v2.yml runs this before its bundle, and ci's
# release-bundle job runs the same file, so ci installs exactly what a release installs and no more.
#
#   bash v2/tools/ops/release/prepare.sh <page folder>
#
# X2: the page folder holds only the body files (bodies.ts), whose preparation reads three.js where the page's body code
# does (mars/viewer). The bundle's appearance tool (install.sh
# appearance) carries its named imports and refuses one that is not installed: zod, through @souls/ground; a template's
# facts are exported, when release.sh names one (EXPORTED), with @souls/world-compiler (#9562). Only that package,
# the ones it names, ground among them, and mars/viewer's are installed, without what only their tests need. The chat-app connector's mcp.tar is the pinned client release with its own packages (#7361).
# Needs node and pnpm on the path.
set -euo pipefail
page=${1:?prepare.sh <page folder>}
case $page in /*) ;; *) page=$PWD/$page ;; esac
cd "$(dirname "$0")/../../../.."
assets=$(mktemp -d "${TMPDIR:-/tmp}/body-assets.XXXXXX")
trap 'rm -rf "$assets"' EXIT
pnpm install --frozen-lockfile --prod --filter mars-campus-viewer --filter '@souls/world-compiler...'
node v2/tools/import-body/prepare.mjs --out "$assets"
node v2/tools/ops/release/bodies.ts --from "$assets" --out "$page"
