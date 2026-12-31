// #11183: whoever sits or stands in a ride or a vehicle of the library has room in its drawing: nothing drawn stands in the
// body, comes down onto the head or up to the chest. A seat's point is the top of the seat, a standing place's its floor. The
// big wheel's cars turn, so its entry says where each rider's feet rest: on the car's drawn floor.
//   node --test apps/web/src/gen-mesh/riders-room.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import * as THREE from 'three';
// @ts-ignore: the drawing of an entry, as the page gets it
import { defOf } from '../../../../tools/entry/look.mjs';
import { partsOf } from './parts-that-hang.ts';
import { bodySlotsOf } from '../v2-engine/take-bodies.ts';

/** Metres over the point: of the largest body that sits (1.07) or stands (2.05), and a hand's width to its chest. */
const OVER = { sit: 1.07, stand: 2.05 }, CHEST = { sit: 0.4, stand: 1.25 }, BEFORE = 0.14;
/** Seats in a closed cabin, where nothing inside is drawn. */
const CLOSED: Record<string, string> = {
  'cable_car red_cabin': 'closed while it waits; on the way the page draws an open car', 'cable_car yellow_cabin': 'as the red one',
  'narrowboat berth': 'under the cabin roof', 'narrowboat galley': 'under the cabin roof',
};
const root = new URL('../../../../content/kinds/', import.meta.url);

test('#11183: every rider of a shipped ride or vehicle has room over the head and before the chest', () => {
  const wrong: string[] = [], closed = new Set<string>(); let seats = 0;
  for (const dir of ['rides', 'vehicles']) for (const f of readdirSync(new URL(dir, root))) {
    const e = JSON.parse(readFileSync(new URL(`${dir}/${f}`, root), 'utf8')), def = defOf(e), args = def?.make?.args ?? def?.args;
    const riders = Object.entries(e.slots ?? {}).filter(([, s]) => (s as { admits: string }).admits === 'body') as [string, { at_mm: number[]; yaw_mdeg?: number; posture?: string }][];
    if (!riders.length || !args?.shapes) continue;
    const at: number[] = []; for (const [, p] of partsOf(args, {}, undefined as never)) for (const t of p.tris) for (const v of t) at.push(...(v as number[]));
    const geo = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(at, 3)); geo.computeBoundingSphere();
    const drawn = new THREE.Mesh(geo, new THREE.MeshBasicMaterial({ side: THREE.DoubleSide }));
    const free = (from: THREE.Vector3, to: THREE.Vector3) => new THREE.Raycaster(from, to).intersectObject(drawn)[0]?.distance ?? Infinity;
    // #12096: a gondola has two, the second 560 mm beside the first (the world's row `i12096_every_place_holds_as_many_as_it_says`)
    const all = f === 'big_wheel.json' ? riders.flatMap(([n, s]) => [[n, s, ''], [n, { ...s, at_mm: [s.at_mm[0] - 560, s.at_mm[1], s.at_mm[2]] }, ' second']] as const) : riders.map(([n, s]) => [n, s, ''] as const);
    for (const [slot, s, which] of all) {
      const name = `${f.replace('.json', '')} ${slot}${which}`; if (s.posture === 'lie' && !CLOSED[name]) continue;
      const how = s.posture === 'sit' ? 'sit' as const : 'stand' as const, yaw = (s.yaw_mdeg ?? 0) / 180_000 * Math.PI, ahead = new THREE.Vector3(Math.sin(yaw), 0, Math.cos(yaw)), aside = new THREE.Vector3(ahead.z, 0, -ahead.x);
      const point = (x: number, y: number, z: number) => new THREE.Vector3(...s.at_mm.map((v) => v / 1000)).addScaledVector(aside, x).addScaledVector(ahead, z).add(new THREE.Vector3(0, y, 0));
      const over = Math.min(...[-0.15, 0, 0.15].flatMap((x) => [-0.1, 0, 0.05].map((z) => free(point(x, 0.12, z), new THREE.Vector3(0, 1, 0)) + 0.12)));
      const before = Math.min(...[-0.15, 0, 0.15].map((x) => free(point(x, CHEST[how], 0), ahead)));
      if (f === 'big_wheel.json') { const feet = bodySlotsOf(e).find((b) => b.row[0] === Object.keys(e.slots).indexOf(slot) + 1)?.feet ?? 0, floor = s.at_mm[1] - Math.round((free(point(0, -0.1, 0.4), new THREE.Vector3(0, -1, 0)) + 0.1) * 1000);
        const wall = Math.round((free(point(0, (feet - s.at_mm[1]) / 1000 + 0.05, 0.2), ahead) + 0.2) * 1000); if (wall < 780) wrong.push(`${name}: the car's wall ${wall} mm before the seat; the toes of a rider of 2 m reach 737`);
        if (Math.abs(feet - floor) > 25) wrong.push(`${name}: feet at ${feet} mm, the car's floor at ${floor}`);
        const side = Math.round(Math.min(...[-1, 1].map((k) => free(point(0, 0.3, 0), aside.clone().multiplyScalar(k)))) * 1000); if (side < 260) wrong.push(`${name}: the car's side ${side} mm from the middle of the rider, whose shoulder is at 250`); }
      seats += 1; const tight = over < OVER[how] || before < BEFORE;
      if (tight && CLOSED[name]) closed.add(name); else if (tight) wrong.push(`${name}: ${Math.round(over * 1000)} mm over the point, ${Math.round(before * 1000)} mm before the chest`);
    }
  }
  assert.deepEqual(wrong, []); assert.ok(seats >= 50, `${seats} seats`);
  assert.deepEqual([...closed].sort(), Object.keys(CLOSED).sort(), 'only seats that are closed in are on the list');
});

// One entry can stand behind two drawings: a world may draw its thing its own way (Eden's big wheel has closed cars whose floor is
// higher than the library's). The feet rest where the entry says, whatever is drawn, so that has to be inside both. Looked at: what is
// drawn under a seat as far down as a leg goes.
test('#11183: where a world draws a thing its own way, the feet of whoever sits in it are not under what is drawn', () => {
  const read = (p: string) => JSON.parse(readFileSync(new URL(p, root), 'utf8')), own = new Map<string, { make?: { args?: { shapes?: unknown[] } } }>();
  for (const b of read('../../worlds/templates/eden-2026.json').batches) for (const { def: d } of b.ops) if (d?.schema === 'def/1') own.set(`${d.name}@${d.version}`, d);
  const entries = new Map<string, unknown>(); for (const dir of readdirSync(root)) if (!dir.includes('.')) for (const f of readdirSync(new URL(dir, root))) if (f.endsWith('.json')) { const e = read(`${dir}/${f}`); entries.set(e.kind, e); }
  const wrong: string[] = []; let seats = 0;
  for (const row of read('../worlds/eden/map.json').rows as { def?: string; entry?: string }[]) {
    const args = own.get(row.def ?? '')?.make?.args, said = args?.shapes ? bodySlotsOf(entries.get(row.entry ?? '')).filter((s) => s.feet !== undefined) : []; if (!said.length) continue;
    // (a template's own drawing may have a rounder rim than the kit's 32 sides: no matter here)
    const shapes = args!.shapes!.map((x) => ({ ...x as object, segments: Math.min(32, (x as { segments?: number }).segments ?? 8) }));
    const at: number[] = []; for (const [, p] of partsOf({ ...args, shapes } as never, {}, undefined as never)) for (const t of p.tris) for (const v of t) at.push(...(v as number[]));
    const geo = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(at, 3)); geo.computeBoundingSphere();
    const drawn = new THREE.Mesh(geo, new THREE.MeshBasicMaterial({ side: THREE.DoubleSide }));
    for (const s of said) {
      const [n, x, y, z] = s.row, low = new THREE.Raycaster(new THREE.Vector3(x / 1000, y / 1000 - 0.1, z / 1000), new THREE.Vector3(0, -1, 0), 0, 0.5).intersectObject(drawn).at(-1);
      if (!low) continue; seats += 1; const under = Math.round(low.point.y * 1000); if (s.feet! < under - 5) wrong.push(`${row.def} seat ${n}: feet at ${s.feet} mm, the lowest it draws under the seat is at ${under}`);
    }
  }
  assert.deepEqual(wrong, []); assert.ok(seats >= 16, `${seats} seats`);
});
