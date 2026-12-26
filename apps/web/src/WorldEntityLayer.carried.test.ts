// #8444, #11201: which moving part carries whoever is in a thing's place, asked for every place for a body in the library, in every state.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import * as THREE from 'three';
// @ts-ignore -- a plain script of tools/, with no types
import { defOf, framesOf } from '../../../tools/entry/look.mjs';
import { WorldEntityLayer } from './WorldEntityLayer.ts';
import { buildKit } from './gen-mesh/kit.mesh.ts';
import { MaterialLib } from './gen-mesh/materials.ts';
import { applyLook } from './gen-mesh/vocab-look.ts';

type Moved = { by: string; mm: number[] };
const kinds = new URL('../../../content/kinds/', import.meta.url), materials = new MaterialLib(), V = () => new THREE.Vector3(), M = () => new THREE.Matrix4();
/** Every place whose body is drawn elsewhere than the world has it, by `kind place, state`: the part whose move that is, and how far, mm. */
const carried = (): Map<string, Moved> => {
  const out = new Map<string, Moved>();
  for (const file of (readdirSync(kinds, { recursive: true }) as string[]).filter((f) => f.endsWith('.json')).sort()) {
    const e = JSON.parse(readFileSync(new URL(file, kinds), 'utf8')), def = defOf(e), places = Object.entries((e.slots ?? {}) as Record<string, { admits: string; at_mm?: number[] }>).filter(([, s]) => s.admits === 'body' && s.at_mm);
    if (!def || !places.length) continue;
    for (const { label, state } of framesOf(e)) {
      const obj = buildKit(def.make.args, { materials, state, tint: (_k: unknown, c: string) => c } as never);
      applyLook(obj, { entity: { id: `x ${label}`, def: def.name, state }, def: { ...def, components: def.components ?? {} }, args: def.make.args, baked: def.size, state, materials, preview: true } as never);
      obj.updateMatrixWorld(true);
      const layer = Object.assign(Object.create(WorldEntityLayer.prototype), { carriers: new Map([['x', null]]), drawn: new Map([['x', { obj }]]), seatPoint: V(), invMove: M(), partRest: M(), partMove: M(), partBox: new THREE.Box3(), restPos: V(), restQuat: new THREE.Quaternion(), restEuler: new THREE.Euler(), restScale: V() }) as WorldEntityLayer;
      for (const [name, s] of places) {
        const at = V().fromArray(s.at_mm!.map((x) => x / 1000)), move = layer.drawnMoveAt('x', at.toArray()); if (!move) continue;
        // (the part is the one that has made this very move from how it was built)
        let by = '?'; obj.traverse((o) => { const r = o.userData.looksRest as { rot: number[]; pos: number[]; scale: number[] } | undefined; if (by !== '?' || !r || !o.parent) return;
          const rest = M().compose(V().fromArray(r.pos), new THREE.Quaternion().setFromEuler(new THREE.Euler(r.rot[0], r.rot[1], r.rot[2], o.rotation.order)), V().fromArray(r.scale)).premultiply(o.parent.matrixWorld), its = o.matrixWorld.clone().multiply(rest.invert());
          if (its.elements.every((x, i) => Math.abs(x - move.elements[i]) < 1e-6)) by = String(o.userData.role); });
        out.set(`${e.kind.split(':')[1]} ${name}, ${label}`, { by, mm: at.clone().applyMatrix4(move).sub(at).multiplyScalar(1000).toArray().map(Math.round) });
      }
    }
  }
  return out;
};

test('#11201: who is in a thing\'s place goes with the part it sits or lies on, and with none that is above it or over it', () => {
  const all = carried(), seats = new Map<string, Set<string>>();
  for (const [at, { by }] of all) { const [where, state] = at.split(', '), [kind, place] = where.split(' '), key = `${kind}, ${state}: ${by}`; seats.set(key, (seats.get(key) ?? new Set()).add(place)); }
  const ring = (name: string, n: number) => Array.from({ length: n }, (_, k) => `${name}_${k + 1}`).join(' ');
  // a kind with a place on a part that moves gets its line here; one more line for a kind that is there already is a fault
  assert.deepEqual(Object.fromEntries([...seats].map(([k, v]) => [k, [...v].join(' ')])), {
    'see_saw, low_end=end_1 (default): boom': 'end_1 end_2', 'see_saw, low_end=end_2: boom': 'end_1 end_2',
    'hammock, swaying=true: body': 'sling', 'sleeping_mat, rolled=true: body': 'mat',
    'big_wheel, under_way=true: wheel': ring('gondola', 16), 'cable_car, under_way=true: gondola': 'red_cabin yellow_cabin', 'carousel, under_way=true: wheel': ring('horse', 6),
    'armchair, reclined=true: flip': 'seat', 'chair, tucked=true: body': 'seat', 'office_chair, spinning=true: body': 'seat', 'stool, spinning=true: body': 'seat',
    'sofa, cushions=squashed: fill': 'seat_1 seat_2 seat_3 arm_l arm_r',
  });
  assert.equal(all.size, 39);
  // the see-saw's riders go down and up with their ends (#8444)
  const ends = (state: string) => ['end_1', 'end_2'].map((end) => all.get(`see_saw ${end}, ${state}`)!.mm[1]);
  assert.deepEqual([ends('low_end=end_1 (default)'), ends('low_end=end_2')], [[-251, 250], [250, -251]]);
});
