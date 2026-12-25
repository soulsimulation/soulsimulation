#!/bin/bash
# `worldd serve` in a control group of its own with the limits of worldd@.service; everything else as it is.
if [ "$1" = serve ]; then
  n=$(find "$CG" -mindepth 1 -maxdepth 1 -type d | wc -l); d=$CG/s$((n + 1))
  sudo mkdir "$d"; echo "${MEM_MAX:-max}" | sudo tee "$d/memory.max" > /dev/null; echo 0 | sudo tee "$d/memory.swap.max" > /dev/null
  echo 1 | sudo tee "$d/memory.oom.group" > /dev/null; echo $$ | sudo tee "$d/cgroup.procs" > /dev/null
  export MALLOC_ARENA_MAX=2
  if [ -f "$MORE" ]; then set -- "$@" $(cat "$MORE"); fi
fi
exec "$REAL/worldd" "$@"
