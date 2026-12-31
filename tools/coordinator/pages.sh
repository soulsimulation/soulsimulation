#!/bin/sh
# Prints the coordinator's two private pages, when this machine has them, at a session's start and after each compaction:
# the owner's priorities and the present state. They lie in the main checkout's ignored .local/, never in git.
d=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || exit 0
for f in PRIORITIES STATE; do p="$(dirname "$d")/.local/coord/now/$f.md"; [ -f "$p" ] && head -c 12000 "$p"; done
exit 0
