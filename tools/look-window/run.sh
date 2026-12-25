#!/bin/bash
# bash run.sh "<command>" "<command>" ...   the page of "after" is built, then each command runs; pictures go into $LOOKS_OUT
cd "$(dirname "$0")" && node build.mjs ../.. || exit 1
for c in "$@"; do echo "== $c"; eval "$c" 2>&1 | cut -c1-9000; done
