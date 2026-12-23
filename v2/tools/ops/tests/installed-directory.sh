#!/usr/bin/env bash
# The directory started with the very line an install writes, in a folder of its own: installed-directory.sh <install.sh> <directoryd> <0: must start, 1: must refuse>
set -uo pipefail
d=$(mktemp -d); mkdir -p "$d/data/directory/placement-backup" "$d/etc"
for k in view mailbox; do openssl rand -hex 32 > "$d/etc/$k.key"; done
line=$(MODE=plan DATA=$d/data ETC=$d/etc DIRECTORY_PORT=7399; eval "$(sed -n '/^directory_args()/,/^}/p' "$1")"; directory_args | sed -n 's/^DIRECTORYD_ARGS=//p')
echo "the install's line: ${line//$d/}"
# shellcheck disable=SC2086
"$2" $line --issuer https://issuer.test --parties https://soul.game > "$d/out" 2>&1 & pid=$!
up=1; for _ in $(seq 20); do sleep 0.5; kill -0 $pid 2> /dev/null || break; (exec 3<> /dev/tcp/127.0.0.1/7399) 2> /dev/null && { up=0; break; }; done
kill $pid 2> /dev/null; wait $pid; sed "s#$d##g" "$d/out" | head -5; ls -A "$d/data/directory"
[ $up = 0 ] && echo "it answers" || echo "it does not start"
[ $up = "$3" ]
