#!/bin/bash
# TRIAL: worldd, whose public stream's folder is a disk of its own that can be frozen
if [ "$1" = serve ]; then
  d=; for ((i = 1; i <= $#; i++)); do [ "${!i}" = --dir ] && { j=$((i + 1)); d="${!j}/views"; }; done
  if [ -n "$d" ] && ! mountpoint -q "$d"; then
    mkdir -p "$d"; rm -rf /tmp/views-was; cp -a "$d" /tmp/views-was
    truncate -s 512M /tmp/views.img; mkfs.ext4 -q /tmp/views.img; sudo mount -o loop /tmp/views.img "$d"; sudo chmod 777 "$d"; sudo rm -rf "$d/lost+found"; cp -a /tmp/views-was/. "$d/" 2>/dev/null
    readlink -f "$d" > /tmp/frozen-at
  fi
fi
exec "$REAL_WORLDD" "$@"
