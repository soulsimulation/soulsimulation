// #12206: the part of a thing that is thrown (a `throw` row of its looks table), drawn where the throw has it at the moment
// shown: in the hand of whoever has it, in the air, or on the ground at a place where nobody stands. The path and the hands
// are one piece of maths (apps/web/src/people/thrown-hands.ts); here it meets the picture. Placed once a frame, after the
// bodies are posed, so the thing never trails the hand it is in, and once the layer has settled which picture of it the frame
// shows (LiveWorld.tsx): one of then or today's, made, taken away, hidden or shown again.
import * as THREE from 'three';
import { isTimed, type LookRow, type Value } from '../../../../packages/form-rules/src/looks.ts';
import { standersAt, thrownAt, thrownThings, type Thrown } from '../people/thrown-hands.ts';
import type { MeshCtx } from './registry.ts';

type P3 = [number, number, number];
/** The picture's own record of a throw, with the part it moves. */
type Drawn = Thrown & { id: string; part: THREE.Object3D; root: THREE.Object3D; mm: Record<string, P3>; away: number };
const drawn = new Set<Drawn>();
/** Of each thing, the picture that was in the scene last. */
const last = new Map<string, Drawn>();
/** One whose picture is in no scene for this many frames sleeps: nothing here keeps the picture any more, and as long as something
 *  else does (a moment of the past the page has kept) it wakes in the frame it is back in a scene, before it is drawn. */
const AWAY = 300;
const asleep = new Set<WeakRef<Drawn>>(), of = new WeakMap<THREE.Object3D, Drawn>();
const _p = new THREE.Vector3();

/** Whether `o` is in a scene, and seen there as far as what it hangs in goes. */
function inScene(o: THREE.Object3D): boolean {
  let at: THREE.Object3D = o;
  for (; at.parent; at = at.parent) if (!at.visible) return false;
  return at.visible && (at as THREE.Scene).isScene === true;
}

/** Whether `t` is the picture of its thing in the scene now. One that has just come there, made for a new state or for another
 *  moment, new or kept from before, goes on from the one it takes the place of: who holds the thing, and who was seen there. */
function isShown(t: Drawn): boolean {
  if (!inScene(t.root)) return false;
  const was = last.get(t.id); if (was === t) return true;
  if (was) { const own = <T extends object>(m: Map<string, T>) => new Map([...m].map(([k, b]) => [k, { ...b }])); t.who = own(was.who); t.seen = own(was.seen); t.came = new Map(was.came); t.us = was.us; }
  t.lies = lying(t.root, t.mm); last.set(t.id, t); return true;
}

/** Takes up the thrown part of a picture made just now, if its kind has one. */
export function throwRole(root: THREE.Object3D, table: LookRow[], ctx: MeshCtx): void {
  for (const r of table) if (r.do === 'throw' && r.from_mm) throwAt(root, r, ctx);
  const row = table.find((r) => r.do === 'throw' && !r.from_mm); if (!row || root.userData.thrown) return;
  let part: THREE.Object3D | undefined; root.traverse((o) => { if (o.userData.role === row.part) part ??= o; });
  const state = (ctx.entity.state ?? {}) as Record<string, Value>, defs = (ctx.def.state ?? {}) as Record<string, { default?: unknown }>;
  const word = (field: string | undefined) => String((field && (state[field] ?? defs[field]?.default)) ?? ''), from = word(row.thrown_by), to = word(row.held_by);
  const mm = row.lies_mm as Record<string, P3> | undefined; if (!part || !mm?.[from] || !mm[to] || !row.range) return;
  const since = state[row.field], [leaves, lands] = row.range;
  const t: Drawn = { id: ctx.entity.id, root, part, mm, away: 0, from, to, leaves: leaves / 1e6, lands: lands / 1e6, arc: (row.arc_mm ?? 0) / 1000, lies: lying(root, mm), who: new Map(), seen: new Map(), came: new Map(),
    // one that stands still has come to its end; a moment before the throw was known shows it as it began
    since: (us) => (!isTimed(since) || !Number(since.per_s) ? Infinity : (Number(since.value) + Math.max(0, us - Number(since.set_us)) * Number(since.per_s) / 1e6) / 1e6),
    shown: () => isShown(t) };
  root.userData.thrown = true;
  part.traverse((o) => { o.userData.animates = true; }); // it never rests with its thing (WorldEntityLayer.freeze), nor is it merged into a batch
  of.set(root, t); take(t);
}
/** #12300: a part thrown at a place, from a point of its thing: on its way while it is the last of those counted, else where it landed.
 *  Nobody holds it there, so its thing's state says it all. */
type Flight = { root: THREE.Object3D; part: THREE.Object3D; from: P3; to: P3; leaves: number; lands: number; arc: number; since(us: number): number };
/** Kept by the part it moves, so it goes when its picture does. */
const flights = new Set<WeakRef<Flight>>();
function throwAt(root: THREE.Object3D, row: LookRow, ctx: MeshCtx): void {
  let part: THREE.Object3D | undefined; root.traverse((o) => { if (o.userData.role === row.part) part ??= o; });
  const state = (ctx.entity.state ?? {}) as Record<string, Value>, defs = (ctx.def.state ?? {}) as Record<string, { default?: unknown }>;
  const mm = row.lies_mm?.[String((row.held_by && (state[row.held_by] ?? defs[row.held_by]?.default)) ?? '')]; if (!part || !mm || !row.range || !row.from_mm) return;
  const m = (p: P3) => p.map((v) => v / 1000) as P3, since = state[row.field!], last = Number(state[row.counts!] ?? defs[row.counts!]?.default ?? 0) === row.nth;
  const f: Flight = { root, part, from: m(row.from_mm), to: m(mm), leaves: row.range[0], lands: row.range[1], arc: (row.arc_mm ?? 0) / 1000,
    since: (us) => !last || !isTimed(since) || !Number(since.per_s) ? Infinity : Number(since.value) + Math.max(0, us - Number(since.set_us)) * Number(since.per_s) / 1e6 };
  part.traverse((o) => { o.userData.animates = true; });
  place(f, null); part.userData.flight = last ? f : undefined; if (last) flights.add(new WeakRef(f));
}
/** Where it is at world time `us` (null: not known, as it landed); whether it has come there. */
function place(f: Flight, us: number | null): boolean {
  const k = us === null ? 1 : Math.min(1, Math.max(0, (f.since(us) - f.leaves) / (f.lands - f.leaves))), at = f.from.map((v, i) => v + (f.to[i] - v) * k);
  f.part.position.set(at[0], at[1] + 4 * f.arc * k * (1 - k), at[2]); return k === 1;
}

const take = (t: Drawn) => { t.away = 0; const rest = [...drawn]; for (const all of [drawn, thrownThings] as Set<Thrown>[]) { all.clear(); all.add(t); for (const x of rest) all.add(x); } };
/** The lying places as the thing stands, world m. */
function lying(root: THREE.Object3D, mm: Record<string, P3>): Record<string, P3> {
  root.updateWorldMatrix(true, false);
  return Object.fromEntries(Object.entries(mm).map(([k, [x, y, z]]) => [k, _p.set(x / 1000, y / 1000, z / 1000).applyMatrix4(root.matrixWorld).toArray() as P3]));
}

/** Every such part, for the world time `clock` tells (null: not known yet). */
export function placeThrown(clock: () => number | bigint | null): void {
  for (const ref of asleep) { const t = ref.deref(); if (!t || inScene(t.root)) asleep.delete(ref); if (t && inScene(t.root)) take(t); }
  if (!drawn.size && !flights.size) return;
  const at = clock(), us = at === null ? null : Number(at);
  for (const ref of flights) { const f = ref.deref(); if (!f || f.part.userData.flight !== f) flights.delete(ref); else if (us !== null && inScene(f.root)) place(f, us); }
  for (const t of drawn) {
    if (!isShown(t)) { if (++t.away > AWAY) { drawn.delete(t); thrownThings.delete(t); if (last.get(t.id) === t) last.delete(t.id); asleep.add(new WeakRef(t)); } continue; }
    t.away = 0; t.lies = lying(t.root, t.mm);
    if (us === null) continue;
    standersAt(t, us);
    const [x, y, z] = thrownAt(t, t.since(us)); if (!t.part.parent) continue;
    t.part.position.copy(t.part.parent.worldToLocal(_p.set(x, y, z)));
  }
}
