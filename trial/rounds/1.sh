#!/usr/bin/env bash
# Looks only. Installs nothing, downloads nothing, writes nothing.
date; uname -sm; . /etc/os-release 2>/dev/null; echo "$PRETTY_NAME"; echo "cpus $(nproc)"; free -h | sed -n 2p; df -h "$HOME" "${TMPDIR:-/tmp}" | cat
for c in git node npm pnpm corepack caddy rustup cargo cc gcc curl tar sha256sum gh; do printf '%-10s %s\n' $c "$(command -v $c || echo MISSING)"; done
git --version; node --version; caddy version; rustup --version 2>&1 | head -1; rustup toolchain list 2>&1 | head; cc --version | head -1; pnpm --version 2>&1 | head -1
echo "home: $PWD"; ls -A | head -30; ls -d "$HOME/.souls" 2>&1; find "$HOME" -maxdepth 3 -name .souls 2>/dev/null
(ss -ltn 2>/dev/null || netstat -ltn) | head -20
