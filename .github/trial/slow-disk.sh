#!/bin/bash
# TRIAL, never merged: a served Eden with ten walking Souls on a disk made slow on purpose; how late its parts, its
# ticks and its answers are. PART: quick, p<ms> and stuck plant the disk's commits (shim.c, the world in memory);
# real-<ms> is an ext4 on a device whose every write takes that long (dm-delay).
# Arms: engine (as it is), public (the public files not synced), stream (none of the stream's files synced): what
# those syncs cost, measured by their absence.
set -eo pipefail
npm install -g pnpm@10.27.0 >/dev/null 2>&1; pnpm install --frozen-lockfile --ignore-scripts --reporter=append-only 2>&1 | tail -1
T() { echo "== $* $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"; }
R=$RUNNER_TEMP/w K=$RUNNER_TEMP/kept; mkdir -p "$R" "$K"
node v2/tools/import-eden/export/export.ts --out "$R/facts.json" | tail -2
T build
(cd v2 && cargo build --release -p worldd -p gatewayd -p driver 2>&1 | grep -v "Compiling\|Download" | tail -5)
B=$PWD/v2/target/release; echo "PROGRAM $(git log -1 --format=%h) worldd $(sha256sum "$B/worldd" | cut -c1-16)"
ms=${PART#*-}; ms=${ms#p}; bad=0
case $PART in
  quick) node -e 'console.log("1000\n".repeat(1000))' > "$R/commits" ;;
  p*) node -e 'console.log("1000\n".repeat(400)+(process.argv[1]*1000+"\n").repeat(20000))' "$ms" > "$R/commits" ;;
  stuck) node -e 'console.log("1000\n".repeat(400)+("10000000\n"+"1000\n".repeat(300)).repeat(200))' > "$R/commits" ;;
  real-*)
    sudo modprobe dm-delay 2>/dev/null || { sudo apt-get update -qq; sudo apt-get install -y -qq "linux-modules-extra-$(uname -r)" >/dev/null; sudo modprobe dm-delay; }
    truncate -s 8G "$R/disk.img"; L=$(sudo losetup -f --show "$R/disk.img"); S=$(sudo blockdev --getsz "$L")
    echo "0 $S delay $L 0 0 $L 0 0" | sudo dmsetup create slow
    sudo mkfs.ext4 -q /dev/mapper/slow; mkdir -p "$R/slow"; sudo mount /dev/mapper/slow "$R/slow"; sudo chown "$(id -u):$(id -g)" "$R/slow"
    slow() { sudo dmsetup suspend slow; echo "0 $S delay $L 0 0 $L 0 $1" | sudo dmsetup load slow; sudo dmsetup resume slow; T "each write takes $1 ms"; } ;;
esac
for arm in engine public stream; do
  T "$PART $arm"; O=$R/$arm; mkdir -p "$O"
  a=(--facts "$R/facts.json" --out "$O" --bin "$B" --seconds "$SECS" --souls 10 --every 5)
  case $arm in public) a+=(--skip /views/) ;; stream) a+=(--skip /views/,/stream-backup/) ;; esac
  case $PART in
    real-*) a+=(--world-in "$R/slow/$arm"); ( until grep -q "world up" "$O/run.txt" 2>/dev/null; do sleep 0.5; done; sleep 15; slow "$ms" ) & ;;
    *) a+=(--world-in "/dev/shm/l6-$arm" --commits "$R/commits") ;;
  esac
  node v2/tools/bench/late-parts/run.mjs "${a[@]}" > "$O/run.txt" 2>&1 || { echo "RED $arm"; bad=1; }
  case $PART in real-*) wait; slow 0 ;; esac
  cat "$O/run.txt"
  echo "HELD BACK: $(grep -ac 'held back' "$O/world.log" || true)"; grep -a 'held back\|watchdog\|said.lost' "$O/world.log" | head -8 || true
  echo "DRIVER"; tail -16 "$O/driver.log" | cut -c1-700; ls "$O/driver" | head
  node .github/trial/longest.mjs "$O" || true
  mkdir -p "$K/$arm"; cp "$O"/{split.json,health.json,samples.jsonl,driver.log,run.txt} "$K/$arm/" 2>/dev/null || true
  gzip -c "$O/world.log" > "$K/$arm/world.log.gz"; gzip -c "$O/disk.log" > "$K/$arm/disk.log.gz"
done
T done; exit $bad
