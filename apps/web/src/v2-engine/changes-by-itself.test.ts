// What a creator's own thing changes by itself is drawn changing: whatever the part is called and whatever its row does to it.
// It starts and stops with the rate the world holds (#11571): a watch with many moving parts, a mill, falling rain.
import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three'; import { registerHooks } from 'node:module'; import { setFlagsFromString } from 'node:v8'; import { runInNewContext } from 'node:vm';
import { buildKit } from '../gen-mesh/kit.mesh.ts'; import { MaterialLib } from '../gen-mesh/materials.ts';
import { applyLook, keptAwake, placeGoing, setLooksClock } from '../gen-mesh/vocab-look.ts';
import { kindDef, shownState } from './creator-kinds.ts';

const S = 1_000_000, SET = 1_798_000_000 * S, MOST = 9_000_000_000_000, everyone = { rule: 'everyone' };
const timed = (n: number, per_s: number) => ({ n, type: 'timed', unit: 'count', default: { value: 0, per_s, set_us: 0 }, min: 0, max: MOST, audience: everyone });
const part = (role: string | undefined, x: number) => ({ kind: 'box', at: [x, 500, 0], size: [100, 100, 100], color: '#c8a040', glow: 500, ...(role ? { role, pivot: [x, 450, 0] } : {}) });
const turns = (p: string, axis: string, field: string, to: number) => ({ part: p, axis, do: 'rotate', field, range: [0, MOST], to: [0, to] });
type Row = Record<string, unknown>;
type Made = { state: Record<string, { n: number }>; d: NonNullable<ReturnType<typeof kindDef>> };
const make = (name: string, state: Record<string, { n: number }>, parts: string[], table: Row[]): Made => ({ state, d: kindDef(`mine:${name}@${'c'.repeat(16)}`, new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: `mine:${name}`, owner: 'thing',
  geometry: { bounds_mm: [3000, 1000, 1000] }, state, looks: { shape: { shapes: [part(undefined, -1400), ...parts.map((p, i) => part(p, i * 200 - 1200))] }, table }, text: { card: name }, card: { text: 'card', category: 'scenery' } })))! });
let made = 0;
/** The thing as the page draws it, in the state the world holds: its fields by number, a timed one as its three numbers. */
function stand(scene: THREE.Scene, { d, state }: Made, held: Record<string, unknown>, id = `t${++made}`) {
  const fields = Object.fromEntries(Object.entries(held).map(([k, v]) => [state[k].n, v])) as never, args = (d.def.make as { args: unknown }).args;
  const root = buildKit(args as never, { materials: new MaterialLib(), tint: (_t: unknown, c: string) => c } as never) as THREE.Object3D;
  applyLook(root, { def: d.def, params: {}, entity: { id, state: shownState(fields, d) }, args, baked: { box: [3, 1, 1] } } as never);
  scene.add(root); return root;
}
const rate = (per_s: number, value = 0, set_us = SET) => ({ value: BigInt(value), per_s: BigInt(per_s), set_us: BigInt(set_us) });
/** One picture as the page makes it, and how each named part is drawn in it: its place in the world, whether it shows, its paint. */
function seen(scene: THREE.Scene, root: THREE.Object3D, us: number): Record<string, string> {
  setLooksClock(() => us); placeGoing(); scene.updateMatrixWorld();
  const out: Record<string, string> = {};
  root.traverse((o) => { const role = o.userData.role as string | undefined; if (!role) return; let m: THREE.MeshStandardMaterial | undefined; o.traverse((c) => { m ??= (c as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined; });
    out[role] = JSON.stringify([o.matrixWorld.elements.map((v) => Math.round(v * 1e5) / 1e5), o.visible, m?.emissiveIntensity, m?.color?.getHexString()]); });
  return out;
}
const kept = (root: THREE.Object3D) => { let n = false; root.traverse((o) => { if (o.userData.animates) n = true; }); return n; };

const WATCH = ['wheel', 'crank', 'needle', 'handle', 'lever'];
const things: [string, Made, Record<string, number>, string[]][] = [
  ['a watch, all its parts', make('watch', { train: timed(28, 20_000), clock: timed(29, 3000) }, WATCH, WATCH.map((p, i) => turns(p, 'y', i < 2 ? 'train' : 'clock', -MOST))), { train: 20_000, clock: 3000 }, WATCH],
  ['a mill', make('mill', { on: { n: 28, type: 'bool', default: true, audience: everyone } as never, turn: timed(29, 12_000) }, ['blade'], [turns('blade', 'z', 'turn', MOST)]), { turn: 12_000 }, ['blade']],
  ['falling rain', make('rain', { falling: timed(30, 400_000) }, ['wheel'], [turns('wheel', 'y', 'falling', MOST)]), { falling: 400_000 }, ['wheel']],
  ['a part of a name the kit does not know', make('orrery', { way: timed(28, 5000) }, ['third_moon'], [turns('third_moon', 'y', 'way', MOST)]), { way: 5000 }, ['third_moon']],
];
test('it moves by itself, starts with a rate the world gives, and stands when that is nought', () => {
  try {
    for (const [name, m, rates, parts] of things) {
      const at = (per: (v: number) => number, set = SET, value = 0) => Object.fromEntries(Object.entries(rates).map(([k, v]) => [k, rate(per(v), value, set)]));
      const scene = new THREE.Scene(), goes = stand(scene, m, at((v) => v));
      const a = seen(scene, goes, SET + 3 * S), b = seen(scene, goes, SET + 10 * S), day = seen(scene, goes, SET + 86_411 * S);
      for (const p of parts) { assert.notEqual(a[p], b[p], `${name}: ${p}`); assert.notEqual(b[p], day[p], `${name}: ${p}, a day on`); }
      assert.ok(kept(goes), `${name}: awake`);
      // an act stops it: the world settles its value then, at no rate
      const stands = stand(scene, m, at(() => 0, SET + 10 * S, 77_000)), c = seen(scene, stands, SET + 11 * S), d = seen(scene, stands, SET + 60 * S);
      for (const p of parts) assert.equal(c[p], d[p], `${name}: ${p} stands`);
      assert.ok(!kept(stands), `${name}: at rest`);
      // and another starts it again, from where it stood
      const again = stand(scene, m, at((v) => v, SET + 60 * S, 77_000)), e = seen(scene, again, SET + 60 * S), f = seen(scene, again, SET + 65 * S);
      for (const p of parts) { assert.equal(e[p], d[p], `${name}: ${p} goes on from there`); assert.notEqual(e[p], f[p], `${name}: ${p} starts`); }
    }
  } finally { setLooksClock(() => null); }
});

test('whatever a row does to the part: turned, slid, stretched, shown, lit, painted, burning', () => {
  const rows: Record<string, Row> = { rotate: { axis: 'z', to: [0, 90_000] }, slide: { axis: 'y', to: [0, 800] }, scale: { to: [1000, 2000] }, show: { to: [0, 1] }, glow: { to: [0, 1000] }, tint: { to: ['#203040', '#ff8800'] }, flame: { to: [100, 1000] } };
  try {
    for (const [does, row] of Object.entries(rows)) {
      const m = make(`by_${does}`, { heat: timed(28, 100) }, ['lid'], [{ part: 'lid', field: 'heat', do: does, range: [0, 1000], ...row }]), scene = new THREE.Scene();
      setLooksClock(() => SET); const goes = stand(scene, m, { heat: rate(100) }), a = seen(scene, goes, SET), was = kept(goes), b = seen(scene, goes, SET + 11 * S);
      assert.notEqual(a.lid, b.lid, does); assert.ok(was, `${does}: awake before it changes`);
      const still = stand(scene, m, { heat: rate(0, 400) }), c = seen(scene, still, SET + S), d = seen(scene, still, SET + 9 * S);
      assert.equal(c.lid, d.lid, `${does}, stopped`); assert.ok(!kept(still), `${does}: at rest`);
    }
  } finally { setLooksClock(() => null); }
});

test('a glow that comes and goes makes few materials; a faint one that stays is as faint as it was said', () => {
  const m = make('beacon', { way: timed(28, 1000), on: { n: 29, type: 'bool', default: true, audience: everyone } as never }, ['light', 'lid'],
    [{ part: 'light', field: 'way', do: 'glow', range: [0, 100_000], to: [0, 1000] }, { part: 'lid', field: 'on', do: 'glow', at: { true: 10, false: 0 } }]), scene = (setLooksClock(() => SET), new THREE.Scene()), root = stand(scene, m, { way: rate(1000, 1700), on: 1n });
  const built = new Set<number>(), strengths = (role: string, us: number) => { seen(scene, root, us); const out = new Set<number>(); root.traverse((o) => { if (o.userData.role === role) o.traverse((c) => { const x = (c as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined; if (x) out.add(x.emissiveIntensity); }); }); return [...out]; };
  try {
    root.traverse((o) => { if (o.userData.role === 'light') o.traverse((c) => { const x = (c as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined; if (x) built.add(x.emissiveIntensity); }); });
    const all = new Set<number>(); for (let i = 0; i <= 1000; i++) for (const v of strengths('light', SET + i * S / 10)) all.add(v);
    assert.ok(all.size > 16 && all.size <= 33, `${all.size} strengths`); const full = Math.max(...all); assert.ok(built.size && [...built, ...all].every((v) => Math.abs(v / full * 32 - Math.round(v / full * 32)) < 1e-6), 'each a 32nd of the whole, as it is built too');
    const faint = strengths('lid', SET + S); assert.ok(faint.length && faint.every((v) => v > 0), `${faint}`);
  } finally { setLooksClock(() => null); }
});

test('it is awake only while it changes: one whose value has come to its end rests again, one that changes once wakes for that', () => {
  const awakeAt = (m: Made, held: Record<string, unknown>, moments: number[]) => {
    const scene = new THREE.Scene(); setLooksClock(() => SET); const root = stand(scene, m, held); let back = 0;
    // the layer's record of a thing it keeps from rest: told to look again each time that changes
    keptAwake.set(root, { noFreeze: true, set thaw(v: boolean) { if (v) back++; } });
    return moments.map((s) => { const look = seen(scene, root, SET + s * S); return [kept(root), look, back] as const; });
  };
  try {
    // from 0 to 1000 at 100 a second: done after ten seconds
    const lid = make('lid', { heat: { ...timed(28, 100), max: 1000 } as never }, ['lid'], [{ part: 'lid', axis: 'y', do: 'slide', field: 'heat', range: [0, 1000], to: [0, 800] }]);
    const l = awakeAt(lid, { heat: rate(100) }, [1, 5, 9, 11, 12, 60, 4]);
    assert.deepEqual(l.map((x) => x[0]), [true, true, true, false, false, false, true], 'awake, at its end, and again after a jump back');
    assert.equal(l[3][1].lid, l[5][1].lid); assert.notEqual(l[2][1].lid, l[3][1].lid); assert.equal(l[3][2], 1, 'let go once'); assert.equal(l[5][2], 1); assert.equal(l[6][2], 2);
    assert.notEqual(l[6][1].lid, l[5][1].lid, 'and drawn as it was then');
    // soil that dries for two days and turns pale at one moment, as the library's plants have it: 2,640,000 at 15 a second
    const plant = make('plant', { water: timed(28, -15) }, ['fill'], [{ part: 'fill', field: 'water', do: 'tint', range: [1_359_999, 1_360_000], to: ['#b8a184', '#3b2b1d'] }]), dry = 176_000;
    const p = awakeAt(plant, { water: rate(-15, 4_000_000) }, [1, 3600, dry - 60, dry - 5, dry + 2, dry + 60]);
    assert.deepEqual(p.map((x) => x[0]), [false, false, false, true, false, false], 'at rest, awake round that moment, at rest');
    assert.equal(p[0][1].fill, p[3][1].fill); assert.notEqual(p[3][1].fill, p[4][1].fill, 'pale'); assert.equal(p[4][1].fill, p[5][1].fill);
    // a jump over that moment while it rests: drawn at once, and the layer told to look again
    const j = awakeAt(plant, { water: rate(-15, 4_000_000) }, [1, dry + 3600]); assert.notEqual(j[0][1].fill, j[1][1].fill); assert.equal(j[1][2], j[0][2] + 1);
    // a gate that slides 800 mm in three hours, a step each 13.5 s: awake all the way, not once for each step
    const gate = make('gate', { way: { ...timed(28, 100), max: 1_080_000 } as never }, ['door'], [{ part: 'door', axis: 'x', do: 'slide', field: 'way', range: [0, 1_080_000], to: [0, 800] }]);
    const g = awakeAt(gate, { way: rate(100) }, Array.from({ length: 300 }, (_, i) => 20 + i)); assert.ok(g.every((x) => x[0])); assert.equal(g.at(-1)![2], g[0][2], 'the layer is told nothing between'); assert.notEqual(g[0][1].door, g.at(-1)![1].door);
    // one that goes round exactly once a second looks the same each second, and is awake all the same
    const round = make('round', { way: timed(28, 360_000) }, ['wheel'], [{ ...turns('wheel', 'y', 'way', 360_000), range: [0, 360_000] }]); assert.deepEqual(awakeAt(round, { way: rate(360_000) }, [1, 2, 3]).map((x) => x[0]), [true, true, true]);
  } finally { setLooksClock(() => null); }
});

const heats = () => make('lid', { heat: { ...timed(28, 100), max: 1000 } as never }, ['lid'], [{ part: 'lid', axis: 'y', do: 'slide', field: 'heat', range: [0, 1000], to: [0, 800] }]);
type Kept = { settled?: boolean; thaw?: boolean; frozen?: THREE.Object3D[]; noFreeze?: boolean; obj: THREE.Object3D };
test('a part that takes its time goes on doing so beside one that changes by itself', async () => {
  const m = make('mill_door', { on: { n: 28, type: 'bool', default: false, audience: everyone } as never, turn: timed(29, 12_000) }, ['blade', 'door'],
    [turns('blade', 'z', 'turn', MOST), { part: 'door', axis: 'y', do: 'slide', field: 'on', at: { true: 800, false: 0 }, over_us: 400_000 }]);
  const door = (root: THREE.Object3D) => { let y = NaN; root.traverse((o) => { if (o.userData.role === 'door') y = Math.round((o.matrixWorld.elements[13] - 0.45) * 1000); }); return y; };
  try {
    setLooksClock(() => SET); const scene = new THREE.Scene(), shut = stand(scene, m, { on: 0n, turn: rate(12_000) }, 'door-1'); seen(scene, shut, SET + S); assert.equal(door(shut), 0); scene.remove(shut);
    const open = stand(scene, m, { on: 1n, turn: rate(12_000) }, 'door-1'), a = seen(scene, open, SET + 2 * S), at = door(open); assert.ok(at < 400, `on its way, not there at once: ${at} mm`);
    scene.remove(open); const again = stand(scene, m, { on: 1n, turn: rate(12_000) }, 'door-1'); seen(scene, again, SET + 2.05 * S); assert.ok(door(again) < 400, 'drawn anew half-way: still on its way'); scene.remove(again); scene.add(open);
    await new Promise((r) => setTimeout(r, 450)); const b = seen(scene, open, SET + 3 * S); assert.equal(door(open), 800, 'and there in the end'); assert.notEqual(a.blade, b.blade);
  } finally { setLooksClock(() => null); }
});

/** The page's own layer with things at rest frozen, as WorldEntityLayer.freeze.test.ts has it. */
async function layerOf() {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('../gen-mesh/index.ts', import.meta.url).href;
  const hooks = registerHooks({ load(url, context, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, context); } });
  const { WorldEntityLayer } = await import('../world/WorldEntityLayer.ts').finally(() => hooks.deregister());
  const layer = new WorldEntityLayer((p: string) => p); layer.active = true; layer.freezeSettled = true;
  const inner = layer as unknown as { drawn: Map<string, Kept>; thingsGroup: THREE.Group }, scene = new THREE.Scene(); scene.add(layer.group); let now = 1000;
  const put = (id: string, m: Made, held: Record<string, unknown>) => { const obj = new THREE.Group(), root = stand(scene, m, held); obj.add(root); inner.thingsGroup.add(obj); const p = new THREE.Vector3();
    inner.drawn.set(id, { settled: true, obj, from: { p, s: 1 }, to: { p: p.clone(), s: 1 }, t0: 0, dur: 0.001, defHash: id } as never); return { root, d: () => inner.drawn.get(id)! }; };
  const picture = (s: number) => { now += 16; setLooksClock(() => SET + s * S); placeGoing(); layer.update(0.016, now); scene.updateMatrixWorld(); };
  return { inner, put, picture };
}
const lidAt = (root: THREE.Object3D) => { let y = NaN; root.traverse((o) => { if (o.userData.role === 'lid') y = Math.round(o.matrixWorld.elements[13] * 1000); }); return y; };

test('in the page\'s layer: kept from rest while it changes, frozen once it is done, woken by a jump back; a copy of it can be made', async () => {
  try {
    setLooksClock(() => SET); const { put, picture } = await layerOf(), a = put('a', heats(), { heat: rate(100) }), still = put('b', heats(), { heat: rate(0, 400) }), done = put('c', heats(), { heat: rate(100, 0, SET - 60 * S) });
    for (const s of [1, 2]) picture(s);
    assert.ok(a.d().noFreeze && !a.d().frozen); assert.ok(still.d().frozen, 'one at no rate rests from the first'); assert.ok(done.d().frozen, 'and one that was at its end already'); const low = lidAt(a.root);
    const copy = a.d().obj.clone(); assert.ok(copy.children.length && !keptAwake.has(copy), 'a copy is a thing of its own');
    // set back by somebody else while it changes (a place whose things come later): it stays awake
    a.d().noFreeze = false; a.d().thaw = true; picture(3); assert.ok(a.d().noFreeze && !a.d().frozen);
    for (const s of [12, 13, 14]) picture(s);
    assert.ok(a.d().frozen && !a.d().noFreeze, 'at its end it rests'); const top = lidAt(a.root); assert.ok(top > low); picture(40); assert.equal(lidAt(a.root), top);
    for (const s of [2, 2.1]) picture(s);
    assert.ok(!a.d().frozen, 'after a jump back it is awake'); assert.equal(lidAt(a.root), low + 8, 'and stands where it stood');
    picture(-59); picture(-58.9); assert.ok(!done.d().frozen, 'so is one that had rested from the first'); assert.equal(lidAt(done.root), low - 72);
  } finally { setLooksClock(() => null); }
});

test('one taken away while it is awake is not kept', async () => {
  setFlagsFromString('--expose-gc'); const gc = runInNewContext('gc') as () => void;
  try {
    setLooksClock(() => SET); const { inner, put, picture } = await layerOf(), ref = (() => { const x = put('gone', heats(), { heat: rate(100) }); picture(1); assert.ok(x.d().noFreeze); const obj = x.d().obj; obj.removeFromParent(); inner.drawn.delete('gone'); return new WeakRef(obj); })();
    for (let i = 0; i < 400; i++) placeGoing();
    for (let i = 0; i < 10 && ref.deref(); i++) { await new Promise((r) => setTimeout(r, 5)); gc(); }
    assert.equal(ref.deref(), undefined);
  } finally { setLooksClock(() => null); }
});
