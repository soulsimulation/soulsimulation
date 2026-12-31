// #8444, #11201: which moving part carries whoever is in a thing's place, asked for every place for a body in the library, in every state.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import * as THREE from 'three';
// @ts-ignore -- a plain script of tools/, with no types
import { defOf, framesOf } from '../../../../tools/entry/look.mjs';
import { WorldEntityLayer } from './WorldEntityLayer.ts';
import { buildKit } from '../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { hangRoles } from '../gen-mesh/hanging.ts';
import { applyLook } from '../gen-mesh/vocab-look.ts';
import { meshFor } from '../gen-mesh/registry.ts';
import { instanceable } from '../drawing/EntityInstancer.ts';
import { drawnMove, still } from '../v2-engine/drawn-frame.ts';

type Moved = { by: string; mm: number[] };
const kinds = new URL('../../../../content/kinds/', import.meta.url), materials = new MaterialLib(), V = () => new THREE.Vector3(), M = () => new THREE.Matrix4();
/** A layer that draws `obj` as thing `x`, no more than `drawnMoveAt` reads. */
const layerOf = (obj: THREE.Object3D, carriers: Map<string, THREE.Matrix4 | null>) => Object.assign(Object.create(WorldEntityLayer.prototype), { sharedPictures: new Map(), partBoxes: new WeakMap(), past: new Map(), carriers, drawn: new Map([['x', { obj }]]), seatPoint: V(), thingInv: M(), invMove: M(), partRest: M(), partMove: M(), partBox: new THREE.Box3(), restPos: V(), restQuat: new THREE.Quaternion(), restEuler: new THREE.Euler(), restScale: V() }) as WorldEntityLayer;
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
      const layer = layerOf(obj, new Map([['x', null]]));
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
    'hammock, swaying=true: hang': 'sling', 'sleeping_mat, rolled=true: body': 'mat',
    'big_wheel, under_way=true: wheel': ring('gondola', 16), 'cable_car, under_way=true: gondola': 'red_cabin yellow_cabin', 'carousel, under_way=true: wheel': ring('horse', 6),
    'armchair, reclined=true: flip': 'seat', 'chair, tucked=true: body': 'seat', 'office_chair, spinning=true: body': 'seat', 'stool, spinning=true: body': 'seat',
    'sofa, cushions=squashed: fill': 'seat_1 seat_2 seat_3 arm_l arm_r',
  });
  assert.equal(all.size, 39);
  // the see-saw's riders go down and up with their ends (#8444)
  const ends = (state: string) => ['end_1', 'end_2'].map((end) => all.get(`see_saw ${end}, ${state}`)!.mm[1]);
  assert.deepEqual([ends('low_end=end_1 (default)'), ends('low_end=end_2')], [[-251, 250], [250, -251]]);
});

test('#11201: whoever is in a moored sailboat stays on the seat while the boat rolls, whichever way it lies', () => {
  const e = JSON.parse(readFileSync(new URL('vehicles/sailboat.json', kinds), 'utf8')), def = defOf(e), up = new THREE.Vector3(0, 1, 0);
  for (const { label, state } of framesOf(e)) for (const yaw of [0, 0.6, 1.2]) {
    const obj = buildKit(def.make.args, { materials, state, tint: (_k: unknown, c: string) => c } as never);
    applyLook(obj, { entity: { id: `x ${label}`, def: def.name, state }, def: { ...def, components: def.components ?? {} }, args: def.make.args, baked: def.size, state, materials, preview: true } as never);
    const rest = M().compose(V().set(40, 3, -25), new THREE.Quaternion().setFromAxisAngle(up, yaw), V().set(1, 1, 1)), carriers = new Map<string, THREE.Matrix4 | null>([['x', null]]);
    const layer = layerOf(obj, carriers);
    for (let k = 0; k < 24; k++) {   // as gen-mesh/motion.ts boatStep draws a boat this long: up to 5 cm of bob, 0.03 rad of roll, 0.011 of pitch, 0.05 of swing
      obj.rotation.order = 'YXZ'; obj.position.set(40, 3 + 0.05 * Math.sin(k), -25); obj.rotation.set(0.011 * Math.sin(k * 1.7), yaw + 0.05 * Math.sin(k * 0.3), 0.03 * Math.sin(k * 0.9)); obj.updateWorldMatrix(true, false);   // (as the layer's frame does: its parts follow at the draw)
      const whole = drawnMove(rest, obj.matrixWorld, M()); carriers.set('x', still(whole) ? null : whole);
      for (const [name, s] of Object.entries(e.slots as Record<string, { at_mm: number[] }>)) {
        const at = V().fromArray(s.at_mm.map((x) => x / 1000)).applyMatrix4(rest), move = layer.drawnMoveAt('x', at.toArray()), off = at.clone().applyMatrix4(move ?? M()).distanceTo(at.clone().applyMatrix4(whole));
        assert.ok(off < 1e-3, `${name}, ${label}, yaw ${yaw}, step ${k}: ${Math.round(off * 1000)} mm off the seat`);
      }
    }
  }
});

test('#11134: whoever is on a thin seat goes with it from its first millimetre; whoever is under it, beside it or under a cover does not', () => {
  // the library's swing, 3 cm from its seat to its lowest point, where a body's place, which comes in whole millimetres, is 0.4 mm under its seat
  const e = JSON.parse(readFileSync(new URL('play/swings.json', kinds), 'utf8')), swing = buildKit(defOf(e).make.args, { materials, tint: (_k: unknown, c: string) => c } as never); swing.position.set(13.4, 1.2344, 99); swing.rotation.y = 0.6; swing.updateMatrixWorld(true); hangRoles(swing, 'x');
  for (const [name, s] of Object.entries(e.slots as Record<string, { at_mm: number[] }>)) for (const angle of [0.002, 0.01, 0.3]) { swing.traverse((o) => { if (o.userData.role === 'hang') o.rotation.x = angle; }); swing.updateMatrixWorld(true);
    const seat = V().fromArray(s.at_mm.map((x) => x / 1000)).applyMatrix4(swing.matrixWorld); seat.y = Math.round(seat.y * 1000) / 1000;
    assert.ok(layerOf(swing, new Map([['x', null]])).drawnMoveAt('x', seat.toArray()), `${name}, ${angle} rad`); }
  // a creator's board, 50 by 30 cm and 2 cm thick with its top 0.6 m up, on ropes that end `low` m under that top
  const goes = (low: number, seat: number[], angle = 0.002) => { const root = new THREE.Group(), part = new THREE.Group(), box = (w: number, h: number, d: number, x: number, y: number) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d)); m.position.set(x, y, 0); part.add(m); };
    part.position.y = 2; part.rotation.x = angle; part.userData.looksRest = { rot: [0, 0, 0], pos: [0, 2, 0], scale: [1, 1, 1] }; root.add(part); box(.5, .02, .3, 0, -1.41); box(.02, 1.4 + low, .02, .24, -(1.4 + low) / 2);
    root.position.set(13.4, 1.2, 99); root.rotation.y = 0.6; root.updateMatrixWorld(true); return !!layerOf(root, new Map([['x', null]])).drawnMoveAt('x', V().fromArray(seat).applyMatrix4(root.matrixWorld).toArray()); };
  for (const low of [0.03, 0.025, 0.022]) for (const angle of [0.002, -0.01, 0.3]) assert.ok(goes(low, [0, 0.6, 0], angle), `${low * 1000} mm over the lowest point, ${angle} rad`);
  for (const [where, seat] of Object.entries({ 'with 15 mm of it under them, as under a cover': [0, 0.595, 0], 'just under it': [0, 0.57, 0], 'on the ground under it': [0, 0, 0], 'beside it': [0.45, 0.6, 0], 'behind it': [0, 0.6, -0.35] })) assert.ok(!goes(0.02, seat), where);
});

test('#8444: whoever rides a part goes with it in the same frame in which the whole thing has moved', () => {
  const e = JSON.parse(readFileSync(new URL('play/see_saw.json', kinds), 'utf8')), def = defOf(e), { label, state } = framesOf(e)[1];
  const obj = buildKit(def.make.args, { materials, state, tint: (_k: unknown, c: string) => c } as never);
  applyLook(obj, { entity: { id: `x ${label}`, def: def.name, state }, def: { ...def, components: def.components ?? {} }, args: def.make.args, baked: def.size, state, materials, preview: true } as never);
  obj.updateMatrixWorld(true);
  const carriers = new Map<string, THREE.Matrix4 | null>([['x', null]]), layer = layerOf(obj, carriers);
  obj.position.set(3, .4, -2); obj.rotation.set(0, .5, .02); obj.updateWorldMatrix(true, false); carriers.set('x', drawnMove(M(), obj.matrixWorld, M()));   // (its parts have the matrices of the frame before)
  const at = e.slots.end_1.at_mm.map((x: number) => x / 1000), now = layer.drawnMoveAt('x', at)!.clone(); obj.updateMatrixWorld(true);
  const drawn = V().fromArray(at).applyMatrix4(now), right = V().fromArray(at).applyMatrix4(layer.drawnMoveAt('x', at)!);
  assert.ok(right.distanceTo(V().fromArray(at).applyMatrix4(carriers.get('x')!)) > .2, 'its end has gone up or down');
  assert.ok(drawn.distanceTo(right) < 1e-6, `${Math.round(drawn.distanceTo(right) * 1000)} mm behind`);
});

test('#12267: whoever sits on a thing that shares its picture with others in its state goes with the part, as on one with a picture of its own', () => {
  let shared = 0; const off = new Map<string, number>();
  for (const file of (readdirSync(kinds, { recursive: true }) as string[]).filter((f) => f.endsWith('.json')).sort()) {
    const e = JSON.parse(readFileSync(new URL(file, kinds), 'utf8')), def = defOf(e), places = Object.entries((e.slots ?? {}) as Record<string, { admits: string; at_mm?: number[] }>).filter(([, s]) => s.admits === 'body' && s.at_mm);
    if (!def || !places.length) continue;
    for (const { label, state } of framesOf(e)) {
      const ctx = (preview: boolean) => ({ entity: { id: `s ${def.name} ${label}`, def: def.name, state, params: {} }, def: { ...def, hash: def.name, tags: def.tags ?? [], components: def.components ?? {} }, params: {}, args: def.make.args, baked: def.size, state, materials, preview, tint: (_k: unknown, c: string) => c }) as never;
      const b = meshFor({ ...def, hash: def.name, tags: def.tags ?? [] } as never)!, key = b.instanceKey?.(ctx(false)), obj = b.build(ctx(false)); if (!key || !obj || !instanceable(obj)) continue;
      shared++;
      const its = b.build(ctx(true))!, place = (o: THREE.Object3D) => { o.position.set(13.4, 1.2, 99); o.rotation.set(0, .6, 0); o.updateMatrixWorld(true); return o; };
      const alone = layerOf(place(its), new Map([['x', null]])), many = layerOf(new THREE.Object3D(), new Map([['x', null]]));
      Object.assign(many, { sharedPictures: new Map([[key, obj]]), drawn: new Map([['x', { obj: place(new THREE.Object3D()), inst: key }]]) });
      for (const [name, s] of places) {
        const at = V().fromArray(s.at_mm!.map((x) => x / 1000)).applyMatrix4(its.matrixWorld), to = (l: WorldEntityLayer) => at.clone().applyMatrix4(l.drawnMoveAt('x', at.toArray()) ?? M()), d = Math.max(to(alone).distanceTo(to(many)), to(alone).distanceTo(to(many)));   // (asked twice: the second time by the boxes it has kept)
        if (d > 1e-4) off.set(`${def.name} ${name}, ${label}`, Math.round(d * 1000));
      }
    }
  }
  assert.ok(shared > 40, `${shared} pictures that things share`); assert.deepEqual([...off], []);
});

test('#11206: looking back, whoever is on a see-saw goes with the plank as it lay then, not as it lies now', () => {
  const e = JSON.parse(readFileSync(new URL('play/see_saw.json', kinds), 'utf8')), def = defOf(e), pose = { p: [15, 1.2, 106] as const, q: [Math.cos(.3), 0, Math.sin(.3), 0] as const };
  // each picture as the layer places it: today's by its own place, the one of then on its stand (pictureThen), which the frame has not worked out yet
  const [now, then] = framesOf(e).slice(0, 2).map(({ label, state }: { label: string; state: unknown }, i: number) => {
    const obj = buildKit(def.make.args, { materials, state, tint: (_k: unknown, c: string) => c } as never), stand = new THREE.Group(); stand.add(obj);
    applyLook(obj, { entity: { id: `x ${label}`, def: def.name, state }, def: { ...def, components: def.components ?? {} }, args: def.make.args, baked: def.size, state, materials, preview: true } as never);
    stand.position.set(...pose.p); stand.quaternion.set(pose.q[1], pose.q[2], pose.q[3], pose.q[0]); if (i === 0) stand.updateMatrixWorld(true); return stand;
  });
  const layer = layerOf(now, new Map([['x', null]])), past = (layer as unknown as { past: Map<string, unknown> }).past, up = (end: string, on = now.matrixWorld) => { const at = V().fromArray(e.slots[end].at_mm.map((x: number) => x / 1000)).applyMatrix4(on); return Math.round((at.clone().applyMatrix4(layer.drawnMoveAt('x', at.toArray()) ?? M()).y - at.y) * 1000); };
  const ends = (on?: THREE.Matrix4) => ['end_1', 'end_2'].map((end) => up(end, on));
  assert.deepEqual(ends(), [-251, 250], 'today');
  past.set('x', { pose: null }); past.set('x@then', { pose, made: { object: then } });
  assert.deepEqual(ends(), [250, -251], 'then');
  // gone on by one frame, and turned: its riders are asked for before anything has worked out where it stands now
  then.position.set(17, 1.2, 104); then.rotation.y = 2; const on = M().compose(then.position, then.quaternion, then.scale);
  assert.deepEqual(ends(on), [250, -251], 'a frame later');
  past.set('x@then', { pose: null, made: { object: then } });
  assert.deepEqual(ends(), [-251, 250], 'one that is not shown carries nobody');
});
