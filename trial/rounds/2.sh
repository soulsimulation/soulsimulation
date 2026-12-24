#!/usr/bin/env bash
# Owner's yes: clone, published programs (kit 2.48), a world as Souls is today; then the swim change, one engine build, the same acts.
unset CI            # run.sh builds another way when CI is set; this is a person's computer
export RUSTUP_TERM_COLOR=never CARGO_TERM_COLOR=never CARGO_TERM_PROGRESS_WHEN=never GIT_TERMINAL_PROMPT=0
SHA=03579d68d4524d16a7a0df14cd0e95a930e2c93d
R=$PWD/souls-mine; W=$PWD/souls-mine-notes; mkdir -p "$W"; cd "$HOME" || exit 1
say() { echo "[$(date +%H:%M:%S)] $*"; }
short() { head -c "${1:-600}"; echo; }

cat > "$W/pos.mjs" <<'J'
// Reads `god describe <body>` again and again; prints seconds, x, z (m) and the speed since the sample before.
import { spawnSync } from 'node:child_process';
const [god, body, secs, label] = process.argv.slice(2), t0 = Date.now(), rows = [];
const at = (o) => { if (!o || typeof o !== 'object') return null; if (Array.isArray(o.at) && o.at.length >= 2) return o.at; for (const v of Object.values(o)) { const f = at(v); if (f) return f; } return null; };
let raw = '';
while (Date.now() - t0 < Number(secs) * 1000) {
  const a = Date.now(), r = spawnSync(god, ['describe', body], { encoding: 'utf8', timeout: 20000 }), b = Date.now();
  raw = (r.stdout || r.stderr || '').trim();
  let p = null; try { p = at(JSON.parse(raw.split('\n').at(-1))); } catch {}
  if (p) rows.push([((a + b) / 2 - t0) / 1000, ...p]);
  await new Promise((k) => setTimeout(k, 400));
}
console.log(`-- ${label}: ${rows.length} samples; last raw answer: ${raw.slice(0, 300)}`);
let was = null;
for (const r of rows) {
  const k = Math.abs(r[1]) > 500 || Math.abs(r.at(-1)) > 500 ? 1000 : 1, x = r[1] / k, z = r.at(-1) / k, y = r.length > 3 ? r[2] / k : null;
  if (was && x === was[1] && z === was[2]) continue;
  const v = was ? Math.hypot(x - was[1], z - was[2]) / (r[0] - was[0]) : 0;
  console.log(`${r[0].toFixed(1)}s x ${x.toFixed(2)} y ${y} z ${z.toFixed(2)}  ${v.toFixed(2)} m/s`);
  was = [r[0], x, z];
}
J

start() { # start <log>, with the environment given by the caller; waits for the line `end`
  cd "$R" || exit 1
  setsid nohup v2/tools/dev/run.sh --copy pond-village > "$1" 2>&1 < /dev/null &
  RUN=$!; echo $RUN > "$W/run.pid"; local t0=$SECONDS
  until grep -q '^end ' "$1"; do
    kill -0 $RUN 2>/dev/null || { say "run.sh ended early"; tail -n 60 "$1" | cut -c1-300; return 1; }
    [ $((SECONDS - t0)) -gt "$2" ] && { say "no line end after $2 s"; tail -n 30 "$1" | cut -c1-300; return 1; }
    sleep 1
  done
  say "line end after $((SECONDS - t0)) s"; grep -E '^(ready|world|copy|soul|god|end) ' "$1" | cut -c1-260
  D=$(sed -n 's|^soul  \(.*\)/soul look.*|\1|p' "$1"); [ -n "$D" ]
}
timed() { local a b; a=$(date +%s%N); "$@" > "$W/out" 2>&1; b=$(date +%s%N); echo "\$ ${*/#$D\//} -> $(( (b-a)/1000000 )) ms"; short 700 < "$W/out"; }
acts() { # the same acts in each world
  timed "$D/soul" act life:join --wait
  "$D/soul" look 2>&1 | short 900
  timed "$D/soul" act bank-bench --wait
  BODY=$("$D/soul" status 2>/dev/null | node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{for(const l of s.trim().split("\n").reverse())try{const j=JSON.parse(l);if(j.body){console.log(j.body);return}}catch{};const m=/"body":"([^"]+)"/.exec(s);if(m)console.log(m[1])})')
  say "body $BODY"
  "$D/god" describe "$BODY" 2>&1 | short 500
  timed "$D/soul" act walk:-42,0 --wait
  node "$W/pos.mjs" "$D/god" "$BODY" 45 "$1: east bank to west bank (-42,0) to (-66,0)" > "$W/s1" 2>&1 & S=$!
  timed "$D/soul" act walk:-66,0 --wait; wait $S; head -n 60 "$W/s1"
  node "$W/pos.mjs" "$D/god" "$BODY" 35 "$1: from the west bank to the pond's middle (-53,0)" > "$W/s2" 2>&1 & S=$!
  timed "$D/soul" act walk:-53,0 --wait; wait $S; head -n 40 "$W/s2"
  "$D/soul" look 2>&1 | short 700
  echo "world log, last lines:"; tail -n 6 "$D/logs/worldd.log" | cut -c1-240
}

say "1. sources"
[ -d "$R/.git" ] || git clone -q --depth 1 https://github.com/soulsimulation/soulsimulation "$R" || exit 1
cd "$R" || exit 1
[ "$(git rev-parse HEAD)" = $SHA ] || { say "main is now $(git rev-parse --short HEAD); taking the commit I read"; git fetch -q --depth 1 origin $SHA && git checkout -q $SHA; }
git switch -q -c swim-as-fast-as-walk 2>/dev/null || git switch -q swim-as-fast-as-walk; git log -1 --format='%h %cd'; du -sh "$R" | cut -f1

say "2. published programs"
mkdir -p .local/kit && (cd .local/kit && for f in tar.gz sha256; do curl -fsSLO https://github.com/soulsimulation/soulsimulation/releases/download/kit-2.48/souls-kit-2.48.$f || exit 1; done
  sha256sum -c souls-kit-2.48.sha256 && tar -xzf souls-kit-2.48.tar.gz) || { say "kit failed"; exit 1; }

say "3. the world as Souls is today"
export V2_BIN="$R/.local/kit/bin/linux-x64" V2_REPLICA_PKG="$R/.local/kit/lib"
if start "$W/before.log" 300; then acts BEFORE; fi
kill "$RUN" 2>/dev/null; for i in $(seq 30); do kill -0 "$RUN" 2>/dev/null || break; sleep 1; done
say "stopped; folder gone: $([ -e "${D:-/none}" ] && echo no || echo yes)"
unset V2_BIN V2_REPLICA_PKG D

say "4. the change"
cd "$R" || exit 1
cat > "$W/swim.patch" <<'PATCH'
diff --git a/v2/crates/sim/src/gaits/mod.rs b/v2/crates/sim/src/gaits/mod.rs
index e2c4107..7f89fd1 100644
--- a/v2/crates/sim/src/gaits/mod.rs
+++ b/v2/crates/sim/src/gaits/mod.rs
@@ -3,7 +3,7 @@
 //! hill covers the same distance on the ground as one on the flat; the steep cells it may not stand on are cut from the
 //! open ground (`crate::ground`, [`crate::ground::STEEP`]).
 //!
-//! Starting values are today's (walk 1.4, jog 2.5, run 4.0, wade 0.9, swim 0.8 m/s). Walk, jog and run are used on
+//! Starting values are today's (walk 1.4, jog 2.5, run 4.0, wade 0.9 m/s), but for swimming, which goes at a walk's 1.4 m/s. Walk, jog and run are used on
 //! dry ground; wading on ground under at most [`WADE_DEPTH`] of water, swimming on the water's surface where it is
 //! deeper (N11b, #3198: the open ground's water pieces, `crate::ground::OpenGround::cut_water`).
 
@@ -52,7 +52,7 @@ pub const WADE: Gait = Gait {
 };
 pub const SWIM: Gait = Gait {
     name: "swim",
-    speed: 800_000,
+    speed: 1_400_000,
     on: &[Ground::Water],
 };
 
diff --git a/v2/crates/sim/src/host/mod.rs b/v2/crates/sim/src/host/mod.rs
index 70db6ce..9af8f15 100644
--- a/v2/crates/sim/src/host/mod.rs
+++ b/v2/crates/sim/src/host/mod.rs
@@ -1070,6 +1070,8 @@ pub type ReachKey = (Id, Id, u64, Id);
 pub struct Wants {
     /// Non-default admitted classes of this exact body snapshot.
     pub classes: BTreeMap<Id, replica::kinds::sizes::Size>,
+    /// The bodies off dry ground and theirs, so that the planner's town knows who is in the water.
+    pub grounds: BTreeMap<Id, crate::gaits::Ground>,
     /// The tick's end, world time: the spot tables are written for it.
     pub at: Micros,
     /// Every body's mark, for the spot tables (N9): `None` in a batch of reach questions alone, which writes none.
diff --git a/v2/crates/sim/src/planner/mod.rs b/v2/crates/sim/src/planner/mod.rs
index 5a2b944..9786997 100644
--- a/v2/crates/sim/src/planner/mod.rs
+++ b/v2/crates/sim/src/planner/mod.rs
@@ -330,7 +330,10 @@ impl Planner {
         };
         let Some(s) = self
             .town
-            .surfaces_for(self.town.size_of(body.id))
+            .surfaces_on(
+                self.town.size_of(body.id),
+                self.town.water.ground(body.id),
+            )
             .and_then(|s| s.get(&surface))
         else {
             return Ok(*body);
@@ -361,6 +364,7 @@ impl Planner {
             out.map = Some(Arc::clone(map));
         }
         self.town.body_classes.clone_from(&w.classes);
+        self.town.water.grounds.clone_from(&w.grounds);
         if let Some(marks) = &w.marks {
             trace.line("spots-start", String::new);
             let result = self.town.spots(marks, w.at);
diff --git a/v2/crates/sim/src/walk/town.rs b/v2/crates/sim/src/walk/town.rs
index 316796e..c858207 100644
--- a/v2/crates/sim/src/walk/town.rs
+++ b/v2/crates/sim/src/walk/town.rs
@@ -1425,6 +1425,15 @@ impl Town {
         }
     }
 
+    /// Every body wades and swims from now on, but one [`Town::allow`] gives other abilities. The wet surfaces are cut now.
+    pub fn everyone_swims(&mut self) {
+        self.water.everyone = true;
+        if !self.water.built {
+            self.water
+                .cut(&self.map, self.ground, self.basis.open.terrain.as_ref());
+        }
+    }
+
     /// The surfaces a body of class `size` steps on while it stands on `ground` (#3225): its class's on dry ground,
     /// the open ground's wet surfaces otherwise (the standard class only).
     pub fn surfaces_on(
diff --git a/v2/crates/sim/src/walk/water.rs b/v2/crates/sim/src/walk/water.rs
index 506c0e8..5fcfb13 100644
--- a/v2/crates/sim/src/walk/water.rs
+++ b/v2/crates/sim/src/walk/water.rs
@@ -27,6 +27,8 @@ use crate::routes::{CLIMB, HANDS, Map, Mask, Spot, needs};
 
 /// What a body not listed in [`Water::abilities`] has: hands, and the climb up a ladder (racks T6).
 pub const WALKER: Mask = HANDS | CLIMB;
+/// What a body not listed has in a town where everyone swims ([`Water::everyone`]): a walker's, and wading and swimming.
+pub const SWIMMER: Mask = WALKER | crate::routes::WADE | crate::routes::SWIM;
 use replica::effects::Refusal;
 use replica::ids::Id;
 use replica::pose::Vec3;
@@ -36,8 +38,10 @@ use std::sync::Arc;
 /// The open ground's wet surfaces and each body's abilities and ground.
 #[derive(Clone, Default)]
 pub struct Water {
-    /// Each body's abilities; a body not listed has [`WALKER`]'s.
+    /// Each body's abilities; a body not listed has [`WALKER`]'s, or [`SWIMMER`]'s where everyone swims.
     pub abilities: BTreeMap<Id, Mask>,
+    /// Whether a body not listed wades and swims: so in a served world (`Town::everyone_swims`).
+    pub everyone: bool,
     /// The bodies off dry ground and theirs, as the controller left them at the tick's start.
     pub grounds: BTreeMap<Id, Ground>,
     /// Wading ground and water: each a surface of the open ground with its pieces' numbers in the map.
@@ -62,9 +66,10 @@ fn spot_at(map: &Map, q: u32, p: Vec3) -> Spot {
 }
 
 impl Water {
-    /// `body`'s abilities: [`WALKER`]'s when not listed.
+    /// `body`'s abilities: [`WALKER`]'s when not listed, or [`SWIMMER`]'s where everyone swims.
     pub fn has(&self, body: Id) -> Mask {
-        self.abilities.get(&body).copied().unwrap_or(WALKER)
+        let unlisted = if self.everyone { SWIMMER } else { WALKER };
+        self.abilities.get(&body).copied().unwrap_or(unlisted)
     }
 
     /// The ground `body` stands on.
diff --git a/v2/crates/worldd/src/bodies.rs b/v2/crates/worldd/src/bodies.rs
index c478669..e583e71 100644
--- a/v2/crates/worldd/src/bodies.rs
+++ b/v2/crates/worldd/src/bodies.rs
@@ -746,6 +746,9 @@ impl Bodies {
         // The spot tables' record is a test's: a served world keeps none (#2803).
         town.spots.forget_record();
         copy.spots.forget_record();
+        // Every Soul wades and swims: in the world's town, and in the planner's, which finds the ways.
+        town.everyone_swims();
+        copy.everyone_swims();
         let planner = Thread::spawn(Planner::new(copy)).map_err(|e| Refusal {
             name: "planner-thread",
             detail: e.to_string(),
@@ -2097,6 +2100,7 @@ impl Bodies {
 
     /// Hands a batch to the planner, counted (S8).
     fn send(&mut self, mut w: Wants) {
+        w.grounds.clone_from(&self.town.water.grounds);
         for (body, _, order) in &w.places {
             let size = self.town.size_of(body.id);
             if size > Size::Standard && self.walked_to.contains_key(order) {
PATCH
if git diff --quiet; then git apply "$W/swim.patch" || { say "the change does not apply"; exit 1; }; fi
git diff --stat

say "5. build and start"
if start "$W/after.log" 2000; then
  grep -E 'engine-build:|warning: unused|Finished' "$W/after.log" | cut -c1-200 | head -12
  acts AFTER
  say "left running: run.sh $RUN, folder $D"
fi
df -h "$HOME" | tail -1; du -sh "$R/v2/target" "$R/.local" "$HOME/.cargo" "$HOME/.rustup" 2>/dev/null
say "done after $SECONDS s"
