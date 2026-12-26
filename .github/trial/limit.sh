#!/bin/bash
# TRIAL, never merged: three served worlds that share one limit of threads (a cgroup's pids.max, as a slice's TasksMax).
# A: ten Souls, its disk made slow (every write 1 s), its stream's writer at its most. B: serves and saves beside it on the
# usual disk. C: starts while A is at its most. Does any of them stop, and what says that it got no thread?
# Limits: room = what 63 a world allows (3 x (50 + 63)); tight = what A and B hold, A's most and 12: C cannot get its own.
set -eo pipefail
npm install -g pnpm@10.27.0 >/dev/null 2>&1; pnpm install --frozen-lockfile --ignore-scripts --reporter=append-only 2>&1 | tail -1
T() { echo "== $* $(date -u +%T) load $(cut -d' ' -f1 /proc/loadavg)"; }
R=$RUNNER_TEMP/w K=$RUNNER_TEMP/kept G=/sys/fs/cgroup/l6; mkdir -p "$R" "$K"
node v2/tools/import-eden/export/export.ts --out "$R/facts.json" | tail -1 | cut -c1-120
(cd v2 && cargo build --release -p worldd -p gatewayd -p driver 2>&1 | grep -v "Compiling\|Download" | tail -5)
B=$PWD/v2/target/release; mkdir -p "$R/bin"; ln -s "$B/gatewayd" "$B/driver" "$R/bin/"
printf '#!/bin/bash\n[ "$1" = serve ] && echo $$ | sudo -n tee %s/cgroup.procs >/dev/null\nexec %s/worldd "$@"\n' "$G" "$B" > "$R/bin/worldd"; chmod +x "$R/bin/worldd"
grep -qw pids /sys/fs/cgroup/cgroup.subtree_control || echo +pids | sudo tee /sys/fs/cgroup/cgroup.subtree_control >/dev/null
sudo modprobe dm-delay 2>/dev/null || { sudo apt-get update -qq; sudo apt-get install -y -qq "linux-modules-extra-$(uname -r)" >/dev/null; sudo modprobe dm-delay; }
truncate -s 8G "$R/disk.img"; L=$(sudo losetup -f --show "$R/disk.img"); S=$(sudo blockdev --getsz "$L")
echo "0 $S delay $L 0 0 $L 0 0" | sudo dmsetup create slow
sudo mkfs.ext4 -q /dev/mapper/slow; mkdir -p "$R/slow"; sudo mount /dev/mapper/slow "$R/slow"; sudo chown "$(id -u):$(id -g)" "$R/slow"
slow() { sudo dmsetup suspend slow; echo "0 $S delay $L 0 0 $L 0 $1" | sudo dmsetup load slow; sudo dmsetup resume slow; T "each write takes $1 ms"; }
up() { for _ in $(seq 600); do grep -q "world up\|ended early\|Error" "$1/run.txt" 2>/dev/null && break; sleep 0.5; done; head -1 "$1/run.txt"; }
pid() { { pgrep -f "^$B/worldd serve --dir $1/world " || true; } | head -1; }
tasks() { local p; p=$(pid "$1"); [ -n "$p" ] || { echo 0; return 0; }; { ls "/proc/$p/task" 2>/dev/null || true; } | wc -l; }
world() { local n=$1 at=$2 s=$3 souls=$4; mkdir -p "$O/$n"
  node v2/tools/bench/late-parts/run.mjs --facts "$R/facts.json" --out "$O/$n" --bin "$R/bin" --seconds "$s" --souls "$souls" --every 5 --world-in "$at" > "$O/$n/run.txt" 2>&1 & }
for arm in "room new" "tight new" "tight old"; do
  read -r limit way <<< "$arm"; export L6_SYNC=$way; O=$R/$limit-$way; mkdir -p "$O"
  T "$arm"; sudo mkdir -p "$G"; echo max | sudo tee "$G/pids.max" >/dev/null
  world B "$R/at-B" 200 5; up "$O/B"; world A "$R/slow/A" 180 10; up "$O/A"; sleep 15
  base=$(cat "$G/pids.current"); most=63; [ "$way" = old ] && most=31
  if [ "$limit" = room ]; then max=339; else max=$((base + most + 12)); fi
  echo "$max" | sudo tee "$G/pids.max" >/dev/null; echo "threads: A $(tasks "$R/slow/A"), B $(tasks "$R/at-B"), both $base; limit $max"
  ( while sleep 0.2; do echo "$(date +%s%3N) $(cat "$G/pids.current") $(tasks "$R/slow/A") $(tasks "$R/at-B") $(tasks "$R/at-C")"; done > "$O/tasks.txt" ) & W=$!
  slow 1000; sleep 45; T "C starts"; world C "$R/at-C" 40 2; up "$O/C"; sleep 45; T "over"
  for n in A B C; do
    at=$R/at-$n; [ $n = A ] && at=$R/slow/A
    p=$(pid "$at"); echo "$n: $([ -n "$p" ] && echo "alive, $(tasks "$at") threads" || echo "not running")"
    [ -f "$at/world/health.json" ] && node -e 'const h=JSON.parse(require("fs").readFileSync(process.argv[1]));const w=(o,p="")=>Object.entries(o).flatMap(([k,v])=>v&&typeof v=="object"?w(v,p+k+"."):[[p+k,v]]);console.log("  health",JSON.stringify(Object.fromEntries(w(h).filter(([k])=>/checkpoint|tick$|state|degraded|stream_named|at_unix/.test(k)))).slice(0,600))' "$at/world/health.json" || true
  done
  echo "times the limit refused a thread: $(cat "$G/pids.events" | tr '\n' ' ')"
  slow 0; wait $(jobs -p | grep -vx "$W") || true; kill "$W" 2>/dev/null || true
  sort -k2n "$O/tasks.txt" | tail -1 | sed 's/^/most at once (ms, all, A, B, C): /'; sort -k3n "$O/tasks.txt" | tail -1 | sed 's/^/most of A: /'
  for n in A B C; do echo "--- $n"; head -12 "$O/$n/run.txt" | cut -c1-400; grep -a "panicked\|os error 11\|temporarily unavailable\|degraded\|no thread\|spawn" "$O/$n/world.log" | cut -c1-260 | sort | uniq -c | sort -rn | head -14; done 2>/dev/null || true
  mkdir -p "$K/$limit-$way"; cp "$O/tasks.txt" "$K/$limit-$way/"; for n in A B C; do cp "$O/$n/run.txt" "$K/$limit-$way/$n.txt"; gzip -c "$O/$n/world.log" > "$K/$limit-$way/$n.log.gz"; done 2>/dev/null || true
  rm -rf "$R/slow/A" "$R/at-B" "$R/at-C"; sudo pkill -f "^$B/worldd serve" || true; sleep 2; cat "$G/cgroup.procs" | wc -l; sudo rmdir "$G" || true
done
T done
