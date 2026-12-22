#!/usr/bin/env bash
# Only synthetic receipts, measured observations and the silent page recording.
set -euo pipefail
umask 077
case "$YARD" in 1|2) ;; *) exit 2;; esac
dir="$STAGE_CHECKOUT/.local/yard-$YARD"
if ! test -d "$dir"; then echo "No yard started"; exit 0; fi
rc=0
mkdir evidence
node .github/scripts/stage-run/gather.mjs "$YARD" "$GITHUB_WORKSPACE/evidence/clients" || rc=1
node .github/scripts/stage-angle/observe.mjs "$YARD" > evidence/audit.json || rc=1
node .github/scripts/stage-page/check-film.mjs "$dir" > evidence/film.json 2>/dev/null || rc=1
node .github/scripts/stage-page/retain-film.mjs "$dir" || rc=1
for name in observer.json ready.json; do
  file="$dir/film/$name"
  if test -f "$file" && ! test -L "$file"; then cp "$file" "evidence/$name"; fi
done
for f in evidence/*.json; do
  if ! node engine/tools/proof/publication.mjs "$f" >/dev/null 2>&1; then
    mv "$f" "$RUNNER_TEMP/$(basename "$f").withheld"
    rc=1
  fi
done
if test -d "$dir/canvas" && ! test -L "$dir/canvas"; then
  mkdir evidence/canvas
  for name in manifest.json take.mp4 take.webm; do
    file="$dir/canvas/$name"
    if test -f "$file" && ! test -L "$file"; then ln "$file" "evidence/canvas/$name"; fi
  done
fi
# Return to the local observer only. No runtime homes or server state.
openssl base64 -d -A -in .github/scripts/stage-return.b64 | openssl x509 -inform DER -out "$RUNNER_TEMP/recipient"
tar -cf - evidence | openssl cms -encrypt -binary -stream -aes-256-cbc -outform DER -out evidence.cms "$RUNNER_TEMP/recipient"
sha256sum evidence.cms > evidence.sha256
exit "$rc"
