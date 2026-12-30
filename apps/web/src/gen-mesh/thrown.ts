// #12206: the part of a thing that is thrown (a `throw` row of its looks table), drawn where the throw has it at the moment
// shown: in the hand of whoever has it, in the air, or on the ground at a place where nobody stands. The path and the hands
// are one piece of maths (mars/viewer/app/engine-view/thrown-hands.ts); here it meets the picture. Placed once a frame, after the
// bodies are posed (vocab-look.ts `placeGoing`), so the thing never trails the hand it is in.
import * as THREE from 'three';
import { isTimed, type LookRow, type Value } from '../../../../packages/form-rules/src/looks.ts';
import { standersAt, thrownAt, thrownThings, type Thrown } from '../../../../mars/viewer/app/engine-view/thrown-hands.ts';
import type { MeshCtx } from './registry.ts';

type P3 = [number, number, number];
/** The picture's own record of a throw, with the part it moves. */
type Drawn = Thrown & { id: string; part: THREE.Object3D; root: THREE.Object3D; mm: Record<string, P3>; away: number };
const drawn = new Set<Drawn>();
/** One whose picture is in no scene for this many frames is let go of, and taken up again when it is drawn. */
const AWAY = 300;
const _p = new THREE.Vector3();

/** Whether `o` is in a scene, and seen there as far as what it hangs in goes. */
function inScene(o: THREE.Object3D): boolean {
  let at: THREE.Object3D = o;
  for (; at.parent; at = at.parent) if (!at.visible) return false;
  return at.visible && (at as THREE.Scene).isScene === true;
}

/** Takes up the thrown part of a picture made just now, if its kind has one. */
export function throwRole(root: THREE.Object3D, table: LookRow[], ctx: MeshCtx): void {
  const row = table.find((r) => r.do === 'throw'); if (!row || root.userData.thrown) return;
  let part: THREE.Object3D | undefined; root.traverse((o) => { if (o.userData.role === row.part) part ??= o; });
  const state = (ctx.entity.state ?? {}) as Record<string, Value>, defs = (ctx.def.state ?? {}) as Record<string, { default?: unknown }>;
  const word = (field: string | undefined) => String((field && (state[field] ?? defs[field]?.default)) ?? ''), from = word(row.thrown_by), to = word(row.held_by);
  const mm = row.lies_mm as Record<string, P3> | undefined; if (!part || !mm?.[from] || !mm[to] || !row.range) return;
  const since = state[row.field], [leaves, lands] = row.range;
  const t: Drawn = { id: ctx.entity.id, root, part, mm, away: 0, from, to, leaves: leaves / 1e6, lands: lands / 1e6, arc: (row.arc_mm ?? 0) / 1000, lies: lying(root, mm), who: new Map(), seen: new Map(), came: new Map(),
    // one that stands still has come to its end; a moment before the throw was known shows it as it began
    since: (us) => (!isTimed(since) || !Number(since.per_s) ? Infinity : (Number(since.value) + Math.max(0, us - Number(since.set_us)) * Number(since.per_s) / 1e6) / 1e6),
    shown: () => inScene(root) };
  root.userData.thrown = true;
  part.traverse((o) => { o.userData.animates = true; }); // it never rests with its thing (WorldEntityLayer.freeze), nor is it merged into a batch
  // whoever stands there goes on holding it as the picture is made again with each change of state
  for (const was of drawn) if (was.id === ctx.entity.id) { t.who = new Map([...was.who].map(([k, b]) => [k, { ...b }])); t.came = new Map(was.came); t.us = was.us; break; }
  take(t);
  let mesh: THREE.Mesh | undefined; part.traverse((o) => { if ((o as THREE.Mesh).isMesh) mesh ??= o as THREE.Mesh; });
  if (mesh) { const before = mesh.onBeforeRender; mesh.onBeforeRender = function (...a) { before.apply(this, a); if (!drawn.has(t)) take(t); }; }
}
const take = (t: Drawn) => { t.away = 0; const rest = [...drawn]; for (const all of [drawn, thrownThings] as Set<Thrown>[]) { all.clear(); all.add(t); for (const x of rest) all.add(x); } };
/** The lying places as the thing stands, world m. */
function lying(root: THREE.Object3D, mm: Record<string, P3>): Record<string, P3> {
  root.updateWorldMatrix(true, false);
  return Object.fromEntries(Object.entries(mm).map(([k, [x, y, z]]) => [k, _p.set(x / 1000, y / 1000, z / 1000).applyMatrix4(root.matrixWorld).toArray() as P3]));
}

/** Every such part, for the world time `clock` tells (null: not known yet). */
export function placeThrown(clock: () => number | bigint | null): void {
  if (!drawn.size) return;
  const at = clock(), us = at === null ? null : Number(at);
  for (const t of drawn) {
    if (!inScene(t.root)) { if (++t.away > AWAY) { drawn.delete(t); thrownThings.delete(t); } continue; }
    t.away = 0; t.lies = lying(t.root, t.mm);
    if (us === null) continue;
    standersAt(t, us);
    const [x, y, z] = thrownAt(t, t.since(us)); if (!t.part.parent) continue;
    t.part.position.copy(t.part.parent.worldToLocal(_p.set(x, y, z)));
  }
}
