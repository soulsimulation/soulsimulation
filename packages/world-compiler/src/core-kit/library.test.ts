// The core library (L4): every family def parses, has a description and tags, stays in budget,
// creatures carry the roles their gait needs, and every point def places in a world.
//   node --test packages/world-compiler/src/core-kit/library.test.ts
import { triBudget } from '../vocab/index.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { expandKitProgram, kitArgs, kitPhysics, kitWhen } from '@souls/generators';
import { CORE_KIT, WorldModel, applyBatch, defSchema, type Refused } from '../index.ts';
import { FAMILY_KITS } from './index.ts';
import { readFileSync } from 'node:fs';

// Over-budget kit defs held on purpose, with the measured count and the reason (budget-holds.json, next to this test).
const HOLDS = JSON.parse(readFileSync(new URL('./budget-holds.json', import.meta.url), 'utf8')).holds as Record<string, { tris: number; why: string }>;

const kit = FAMILY_KITS.filter((d) => d.make.kind === 'gen' && d.make.gen === 'kit/2');

test('family defs parse, are unique, described, tagged, and within the Eden budgets', () => {
  const identities = new Set<string>();
  for (const d of kit) {
    const def = defSchema.parse(d);
    const identity = `${def.name}@${def.version}`;
    assert.ok(!identities.has(identity), `duplicate ${identity}`); identities.add(identity);
    assert.ok(def.description.length > 20, `${def.name}: one-line description`);
    assert.ok(def.tags.length >= 2, `${def.name}: tags`);
    const tris = kitPhysics(kitArgs.parse((def.make as { args: unknown }).args)).tris;
    // VOCAB-MECH: catalogue types are budgeted by their category (vocab.triBudget)
    const budget = def.category ? triBudget(def.category) : def.tags.includes('creature') ? 600 : def.tags.includes('structure') || def.tags.includes('ride') || def.tags.includes('large') ? 6000 : def.tags.includes('vehicle') ? 1200 : 400;
    const hold = HOLDS[identity];
    if (hold) {
      assert.ok(tris > budget, `${identity}: held but within budget (${tris} <= ${budget}); remove its hold`);
      assert.ok(tris <= hold.tris, `${identity}: ${tris} tris > its recorded hold ${hold.tris}`);
    } else assert.ok(tris <= budget, `${def.name}: ${tris} tris > ${budget} (fix it, or hold it in budget-holds.json with a reason)`);
  }
  for (const identity of Object.keys(HOLDS)) assert.ok(identities.has(identity), `${identity}: held but not a kit def; remove its hold`);
  assert.ok(kit.length >= 19, `only ${kit.length} kit defs`);
});

test('creatures: gait roles present (legs swing, heads nod, wings flap, tails wag)', () => {
  const need: Record<string, string[]> = { 'quadruped-walk': ['leg.fl', 'leg.fr', 'leg.bl', 'leg.br', 'head'], 'biped-waddle': ['leg.l', 'leg.r', 'head', 'wing.l', 'wing.r'], 'bird-fly': ['leg.l', 'leg.r', 'wing.l', 'wing.r', 'head'], 'fish-swim': ['tail'] };
  const creatures = kit.filter((d) => (d.tags ?? []).includes('creature'));
  assert.ok(creatures.length >= 19);
  for (const d of creatures) {
    const a = kitArgs.parse((d.make as { args: unknown }).args), roles = new Set(a.shapes.map((s) => s.role).filter(Boolean));
    for (const r of need[a.gait] ?? []) assert.ok(roles.has(r as never), `${d.name}: gait ${a.gait} needs role ${r}`);
    assert.ok(d.components?.behavior, `${d.name}: behavior component`);
  }
});

test('#10998: a looks table finds its part and its field in the picture it is for, and a bowl has its food', () => {
  const tabled = kit.filter((d) => (d.make as { args: { looks_table?: unknown } }).args.looks_table);
  for (const d of tabled) {
    const { shapes, looks_table } = (d.make as unknown as { args: { shapes: { role?: string }[]; looks_table: { part?: string; field?: string }[] } }).args;
    for (const r of looks_table) {
      assert.ok(shapes.some((s) => s.role === r.part), `${d.name}: no part ${r.part}`);
      assert.ok(r.field && d.state?.[r.field], `${d.name}: no field ${r.field}`);
    }
  }
  for (const n of ['bowl', 'stove', 'fridge', 'sink', 'see-saw']) assert.ok(tabled.some((d) => d.name === `core-${n}`), `core-${n} has its kind's table`);
});

test('the library replaces the base kit placeholders (same names) and keeps their slots', () => {
  const byName = new Map(CORE_KIT.map((d) => [d.name, d]));
  for (const n of ['bench', 'table', 'chair', 'tree', 'rock', 'bowl', 'lamp-post', 'fountain']) {
    const d = byName.get(`core-${n}`); if (!d) continue;
    if (!kit.includes(d)) continue;   // not ported yet
    assert.equal(d.make.kind === 'gen' && d.make.gen, 'kit/2', `${n} is a kit def`);
  }
  const bench = byName.get('core-bench'); if (bench && kit.includes(bench)) assert.equal(bench.slots?.length, 2);
  const table = byName.get('core-table'); if (table && kit.includes(table)) assert.ok(table.slots?.some((s) => s.id === 'top'));
});

test('every point def places in a world (water things on a pond), nudged apart', () => {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'library' });
  for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  const pond = applyBatch(w, { ops: [{ op: 'place', def: 'core/pond@1', name: 'pond', shape: { area: [[-200, 180], [200, 180], [200, 220], [-200, 220]] }, params: { depth: 1.5, level: -0.2 } }] }, 'god', 1);
  assert.equal(pond.result.accepted, true);
  let x = -300, fx = -180, prevHalf = 0;   // centre to centre = both half widths + 3 m (a wide vault no longer swallows its neighbour)
  const ops = kit.filter((d) => (d.form ?? 'point') === 'point').map((d) => {
    const version = defSchema.parse(d).version;
    const ref = `core/${d.name.slice(5)}@${version}`;
    const name = `t-${d.name.slice(5)}${version === 1 ? '' : `-v${version}`}`;
    if (d.anchor === 'float') { fx += 4; return { op: 'place', def: ref, name, p: [fx, 200] }; }
    const half = (d.size?.box[0] ?? 1) / 2; x += Math.max(4, prevHalf + half + 3); prevHalf = half; return { op: 'place', def: ref, name, p: [((x + 300) % 560) - 280, -300 + Math.floor((x + 300) / 560) * 60], mode: 'nudge' };   // rows 60 m apart: deep things (a grotto vault) clear the next row
  });
  for (let i = 0; i < ops.length; i += 200) {
    const r = applyBatch(w, { ops: ops.slice(i, i + 200) }, 'god', 2 + i);
    assert.equal(r.result.accepted, true, JSON.stringify((r.result as Refused).failures?.slice(0, 3)));
  }
});

test('perch slots: a robin perches on a tree branch and a lamp; a dog is refused', () => {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'perch' });
  for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  const ok = applyBatch(w, { ops: [
    { op: 'place', tmp: '$t', def: 'core/tree@1', name: 'oak', p: [0, 0] },
    { op: 'place', def: 'core/bird@1', name: 'robin', in: { parent: '$t', slot: 'branch-1' }, params: { behavior: 'perch' } },
    { op: 'place', tmp: '$l', def: 'core/lamp-post@1', name: 'lamp', p: [6, 0] },
    { op: 'place', def: 'core/crow@1', name: 'crow', in: { parent: '$l', slot: 'top' }, params: { behavior: 'perch' } },
  ] }, 'god', 1);
  assert.equal(ok.result.accepted, true, JSON.stringify((ok.result as Refused).failures));
  const robin = w.get('oak/robin')!; assert.ok(w.worldPose(robin).y > 3, 'up in the tree');
  const no = applyBatch(w, { ops: [{ op: 'place', def: 'core/dog@1', in: { parent: 'oak', slot: 'branch-2' } }] }, 'god', 2);
  assert.equal(no.result.accepted, false);
});

// #10182: a bus with an open side is still nothing to walk into: its floor stands higher than a step, and what is solid
// covers it whole, or somebody would stand in it when it drives off.
test('a ride that goes round by itself is solid over its whole floor, however open its sides', () => {
  for (const [name, version] of [['core-open-bus', 1], ['core-open-car', 1], ['core-locomotive', 2], ['core-rail-wagon', 2]] as const) {
    const def = kit.find((d) => d.name === name && d.version === version)!;
    const { colliders, box } = kitPhysics(kitArgs.parse((def.make as { args: unknown }).args));
    const solid = colliders.filter((c) => c.y1 > 0.3 && c.y0 < 1.7);   // what is in the way of somebody on foot
    for (let x = -box[0] / 2 + 0.3; x < box[0] / 2 - 0.3; x += 0.1) for (let z = -box[2] / 2 + 0.3; z < box[2] / 2 - 0.3; z += 0.1) {
      assert.ok(solid.some((c) => Math.abs(x - c.c[0]) <= c.half[0] && Math.abs(z - c.c[1]) <= c.half[1]), `${name}@${version}: open at ${x.toFixed(1)}, ${z.toFixed(1)}`);
    }
  }
});

test('the cabin hearth encloses the fire on three sides without moving the logs or narrowing the approach', () => {
  const def = kit.find((d) => d.name === 'core-hearth' && d.version === 1)!;
  const args = expandKitProgram((def.make as { args: unknown }).args);
  const { box, colliders } = kitPhysics(args);
  const mm = (n: number) => Math.round(n * 1000);
  assert.deepEqual(box.map(mm), [1270, 1410, 795]);
  assert.deepEqual(colliders.map(({ c, half, yaw, y0, y1 }) => [...c.map(mm), ...half.map(mm), yaw, mm(y0), mm(y1)]), [
    [-550, -200, 85, 185, 0, 215, 1185], [550, -200, 85, 185, 0, 215, 1185],
    [-120, 50, 60, 300, 0.6, 240, 360], [120, 50, 60, 300, -0.6, 240, 360],
  ]);
  // Check the actual lining around the burning logs, independent of the decorative stone courses.
  const closed = (...p: number[]) => args.shapes.some(s => s.kind === 'box' && !s.when && !s.yaw && !s.pitch && !s.roll &&
    p.every((v, i) => Math.abs(v - s.at[i]) <= s.size![i] / 2));
  for (const y of [0.25, 0.5, 0.75, 0.95]) {
    for (const x of [-0.4, 0, 0.4]) assert.ok(closed(x, y, -0.3), 'back');
    for (const x of [-0.44, 0.44]) for (const z of [-0.25, 0, 0.2]) assert.ok(closed(x, y, z), 'side');
    assert.ok(!closed(0, y, 0.2), 'open front');
  }
  for (const x of [-0.4, 0, 0.4]) for (const z of [-0.25, 0, 0.25]) assert.ok(closed(x, 0.24, z), 'hearth floor');
  const flames = (state: { on?: boolean }) => args.shapes.filter(s => s.glow && kitWhen(s.when, {}, state)).map(s => s.at);
  assert.deepEqual(flames({}), [[0, 0.3, 0.05]], 'old cabins without state start lit');
  assert.deepEqual(flames({ on: false }), [], 'put out');
  assert.deepEqual(flames({ on: true }), [[0, 0.3, 0.05]], 'relit');
});
