// #11801: a library house whose creator changed one opening is dressed as before everywhere else: the shutters and flower boxes of the
// others, its facade and its roof stay (node --test apps/web/src/gen-mesh/building-one-opening.test.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { coreLibrary } from '@souls/world-compiler';
import { GENERATORS, type Value } from '@souls/generators';
import { buildingLayout } from '../../../../packages/generators/src/building.ts';
import { doorBeam } from '../../../../packages/generators/src/door-frame.ts';
import { expandKitProgram } from '@souls/generators';
import * as THREE from 'three';
import { isHouseDoor, leafToFrame } from './kit-leaf.ts';
import { MaterialLib } from './materials.ts';
import { meshFor } from './registry.ts';
import './kit.mesh.ts';
import { buildingBuffers } from './building-buffers.ts';

const defaults = (fields: Record<string, { default?: unknown }>) => Object.fromEntries(Object.entries(fields).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default as Value]));
const def = coreLibrary().get('core-cottage@5')!, own = defaults({ ...GENERATORS['building/1'].params, ...def.params });

/** Every triangle of the house as drawn, farther than `r` from (x, z). */
function drawn(openings: unknown, seed: number, [x, z]: readonly [number, number], r: number) {
  const params = { ...own, ...(openings ? { openings: openings as Value } : {}) }, L = buildingLayout(params, def.make.kind === 'gen' ? def.make.args as Record<string, unknown> : {}), out: string[] = [];
  for (const s of buildingBuffers({ L, params, presetTrim: undefined, paint: '#888888', seed }).raw) for (let i = 0; i < s.p.length; i += 9) {
    const xyz = Array.from(s.p.slice(i, i + 9)); if ([0, 3, 6].some((k) => Math.hypot(xyz[k] - x, xyz[k + 2] - z) < r)) continue;
    out.push(`${s.k} ${xyz.map((v) => v.toFixed(3)).join(' ')} ${Array.from(s.c.slice(i, i + 3)).map((v) => v.toFixed(3)).join(' ')}`);
  }
  return out.sort();
}

test('one window wider, or closed: all the rest of the house is drawn as it was, whatever its shutters and flowers', () => {
  const win = buildingLayout(own, def.make.kind === 'gen' ? def.make.args as Record<string, unknown> : {}).openings.find((o) => o.id === 'window-1')!;
  const at = [win.at[0], win.at[1]] as const;
  for (const seed of [1, 2, 3, 4, 5, 6]) {
    // the whole wall it is in is cut anew: what lies on the other sides is compared
    const far = (list: unknown) => drawn(list, seed, at, 0).filter((t) => { const p = t.split(' ').slice(1, 10).map(Number); return [2, 5, 8].every((k) => p[k] > win.at[1] + 1); });
    const was = far(undefined); assert.ok(was.length > 1000, `${was.length} triangles`);
    assert.deepEqual(far([{ of: [...at], width: 1.7, height: 1.5, sill: 0.65 }]), was, `wider, seed ${seed}`);
    assert.deepEqual(far([{ of: [...at], shut: true }]), was, `closed, seed ${seed}`);
  }
});

test('a window that had no flower box gets none when it is made wider than shutters go', () => {
  const args = def.make.kind === 'gen' ? def.make.args as Record<string, unknown> : {}, win = buildingLayout(own, args).openings.find((o) => o.id === 'window-1')!, at = [win.at[0], win.at[1]];
  // the flowers of one house: its triangles in the wall-side strip under this window's sill
  const box = (openings: unknown, seed: number) => {
    const params = { ...own, ...(openings ? { openings: openings as Value } : {}) }, L = buildingLayout(params, args); let n = 0;
    for (const s of buildingBuffers({ L, params, presetTrim: undefined, paint: '#888888', seed }).raw) for (let i = 0; i < s.p.length; i += 9) if ([0, 3, 6].every((k) => Math.abs(s.p[i + k] - at[0]) < 1 && s.p[i + k + 2] < at[1] - 0.14 && s.p[i + k + 2] > at[1] - 0.4 && s.p[i + k + 1] > 0.4 && s.p[i + k + 1] < 1.1)) n++;
    return n > 20;
  };
  const seeds = Array.from({ length: 24 }, (_, i) => i + 1), was = seeds.map((s) => box(undefined, s));
  assert.ok(was.includes(true) && was.includes(false), 'some have one, some have none');
  assert.deepEqual(seeds.map((s) => box([{ of: at, floor: 0, width: 1.7, height: 1.35, sill: 0.8 }], s)), was);
});

test('shutters keep to the wall: none past the corner of the house or over the window next to it', () => {
  const args = def.make.kind === 'gen' ? def.make.args as Record<string, unknown> : {}, shape = { ...own, w: 12 }, plan = buildingLayout(shape, args);
  const win = plan.openings.find((o) => o.kind === 'window' && o.exterior && plan.walls[o.wall].side === 'n')!, wall = plan.walls[win.wall], z = win.at[1], x0 = Math.min(wall.a[0], wall.b[0]), len = Math.abs(wall.b[0] - wall.a[0]);
  const here = plan.openings.filter((o) => o.wall === win.wall), clear = here.filter((o) => o !== win).map((o) => ({ of: [...o.at], floor: 0, shut: true }));
  // the plan's own window slid along, and one more, which comes plain
  const slid = (x: number) => ({ of: [...win.at], at: [x, z], floor: 0, width: 0.9 }), more = (x: number) => ({ kind: 'window', at: [x, z], floor: 0, width: 0.9, height: 1.25, sill: 0.9 });
  // how far the shutters go along the wall's outer face, for the seed of a house whose new window has them
  const reach = (list: object[]) => {
    const params = { ...shape, openings: [...clear, ...list] as unknown as Value }, L = buildingLayout(params, args); assert.equal(L.openings.filter((o) => o.wall === win.wall).length, list.length, 'each has room');
    return Array.from({ length: 12 }, (_, i) => { const xs: number[] = [];
      for (const s of buildingBuffers({ L, params, presetTrim: undefined, paint: '#888888', seed: i + 1 }).raw) for (let k = 0; k < s.p.length; k += 3) if (Math.abs(s.p[k + 2] - (z - 0.16)) < 0.002 && s.p[k + 1] > 1.2 && s.p[k + 1] < 2.3 && s.p[k] < x0 + len - 0.3) xs.push(s.p[k]); // the wall goes on along the next room, with windows of its own
      return xs; });
  };
  const mid = x0 + len / 2; assert.ok(len > 3, `${len} m of wall`);
  assert.ok(reach([slid(mid)]).some((xs) => xs.length > 0), 'a window with room has them, in some houses');
  for (const xs of reach([slid(x0 + 0.82)])) assert.ok(!xs.length, 'none past the corner');
  assert.ok(reach([slid(mid - 0.6), more(mid + 0.6)]).every((xs) => !xs.length), 'none between two that stand close');
});

test('over the door thing in a bare doorway the wall is closed down to its beam, and no plinth stands in a wide door', () => {
  const args = def.make.kind === 'gen' ? def.make.args as Record<string, unknown> : {}, front = buildingLayout(own, args).openings.find((o) => o.id === 'front-door')!, beam = doorBeam(front.height, 0.1);
  assert.ok(Math.abs(2.27 * 0.9 - 0.1 - beam) < 1e-9 && beam < front.height - 0.1, `the beam begins ${beam} m over the floor`);
  for (const width of [0.8, 1.2, 1.6, 2]) {
    const L = buildingLayout({ ...own, openings: [{ of: [...front.at], floor: 0, width }] as unknown as Value }, args), doors = L.openings.filter((o) => o.kind === 'door'); assert.equal(doors.find((o) => o.id === 'front-door')!.width, width);
    const tri = buildingBuffers({ L, params: own, presetTrim: undefined, paint: '#888888', seed: 1 }).raw.flatMap((s) => Array.from({ length: s.p.length / 9 }, (_, i) => Array.from(s.p.slice(i * 9, i * 9 + 9))));
    for (const o of doors) {
      const across = L.walls[o.wall].a[0] === L.walls[o.wall].b[0] ? 2 : 0, through = 2 - across, mid = [o.at[0], 0, o.at[1]];
      // what is drawn across the doorway's middle line, seen straight on: is a point `y` over the floor covered?
      const covered = (along: number, y: number) => tri.some((t) => { if ([0, 3, 6].some((k) => Math.abs(t[k + through] - mid[through]) > 0.2)) return false;
        const p = [0, 3, 6].map((k) => [t[k + across] - mid[across] - along, t[k + 1] - 0.1 - y]), side = p.map((a, i) => { const b = p[(i + 1) % 3]; return a[0] * b[1] - a[1] * b[0]; });
        return Math.abs(side[0] + side[1] + side[2]) > 1e-6 && (side.every((v) => v > 0) || side.every((v) => v < 0)); });
      const over = o.width < 0.96 ? o.height : beam; // a doorway too narrow for the door thing stays bare, up to its top
      for (const along of [-0.41, 0.013, 0.42].map((k) => k * o.width)) {
        for (const y of over < o.height ? [beam + 0.01, beam + 0.06, o.height - 0.03] : []) assert.ok(covered(along, y), `${o.id}, ${width} m: open ${y} m over the floor`);
        for (const y of [0.15, 0.31, 1.03, over - 0.03]) assert.ok(!covered(along, y), `${o.id}, ${width} m: something stands in it ${y} m over the floor, ${along} m from its middle`);
      }
    }
  }
});

test('a shut leaf ends at its frame\'s beam and the posts carry it; the beam and what is on the leaf stay', () => {
  const box = (s: { at: number[]; size?: number[]; h?: number; kind: string }) => (s.kind === 'box' ? [s.at[1] - s.size![1] / 2, s.at[1] + s.size![1] / 2] : [s.at[1], s.at[1] + s.h!]);
  const touched: string[] = [];
  for (const d of coreLibrary().all()) {
    if (!isHouseDoor(d) || d.make.kind !== 'gen') continue;
    const was = expandKitProgram(d.make.args, defaults(d.params as Record<string, { default?: unknown }>)), is = leafToFrame(was); if (is === was) continue;
    touched.push(d.ref); assert.equal(is.shapes.length, was.shapes.length);
    const moved = is.shapes.filter((s, i) => s !== was.shapes[i]), beam = is.shapes.find((s) => s.kind === 'extrude' && s.at[1] === 2.27)!;
    assert.ok(was.shapes.includes(beam), 'the beam is as it was'); assert.equal(moved.length, 3, 'the panel and two posts');
    is.shapes.forEach((s, i) => { if (s === was.shapes[i]) return; const [foot, top] = box(s), under = beam.at[1] - top; assert.ok(Math.abs(foot - box(was.shapes[i])[0]) < 1e-9, 'its foot stays'); assert.ok(under > -1e-9 && under <= (s.role ? 0.0121 : 1e-9), `${s.kind} ends ${under} m under the beam`); });
  }
  assert.deepEqual(touched.sort(), ['core-door@1', 'core-door@2', 'core-door@3']);
});

test('a cupboard with a drawer over its door and a gate with air under its beam are drawn as they were built', () => {
  const box = (x: number, foot: number, top: number, w: number, d = 0.1, more = {}) => ({ kind: 'box', at: [x, (foot + top) / 2, 0], size: [w, top - foot, d], color: '#888888', ...more });
  const leaf = (top: number) => box(0, 0.02, top, 0.9, 0.05, { role: 'door', pivot: [-0.45, 0, 0] });
  const cupboard = [box(-0.5, 0, 0.9, 0.04, 0.5), box(0.5, 0, 0.9, 0.04, 0.5), box(0, 0.9, 0.94, 1.1, 0.6), leaf(0.7), box(0, 0.72, 0.89, 0.9, 0.05, { role: 'drawer' })];
  const gate = [box(-0.51, 0, 1.35, 0.1), box(0.51, 0, 1.35, 0.1), box(0, 1.35, 1.45, 1.3, 0.14), leaf(1.2)];
  for (const [ref, shapes, top] of [['v2-cupboard@1', cupboard, 0.7], ['v2-gate@1', gate, 1.2], ['v2-core-door@1', gate, 1.2], ['core-door@2', gate, 1.338]] as const) {
    const def = { ref, name: ref, hash: ref, make: { kind: 'gen', gen: 'kit/2', args: { v: 2, round: 0, shapes } }, tags: [], components: {} };
    const obj = meshFor(def as never)!.build({ def, entity: { id: 'e_a', state: {} }, params: {}, args: def.make.args, materials: new MaterialLib(), tint: (_k: unknown, c: string) => c } as never)!;
    const door = obj.children.filter((o) => o.userData.role === 'door'); assert.ok(door.length, ref);
    const high = Math.max(...door.map((o) => new THREE.Box3().setFromObject(o).max.y)); assert.ok(Math.abs(high - top) < 1e-3, `${ref}: the leaf ends at ${high} m, expected ${top} m`);
  }
});
