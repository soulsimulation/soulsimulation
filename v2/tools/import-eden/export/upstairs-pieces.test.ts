// #8883: in Eden's template no two pieces of furniture in a room upstairs of a storeyed cottage stand in one
// another. The export's replay refuses a piece that crosses its building's walls and rails; it does not hold one
// room's pieces against each other, so a room made shallower can leave a wardrobe in a bed. Rugs lie under things.
//
// Run: node --test v2/tools/import-eden/export/upstairs-pieces.test.ts
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { buildingPhysics } from '../../../../packages/generators/src/building.ts';
import { CORE_KIT } from '../../../../packages/world-compiler/src/core-kit.ts';

type V = [number, number];
type Op = { op?: string; def?: string; name?: string; in?: { parent: string; slot: string }; p?: number[]; r?: number; params?: Record<string, number> };

const TEMPLATE = new URL('../../../../worlds/templates/eden-2026.json', import.meta.url);
/** How far two pieces may stand in one another, metres: the template's coordinates are rounded to the millimetre. */
const SLACK = 0.01;

const def = (ref: string) => { const [name, v] = ref.replace('core/', 'core-').split('@'); return CORE_KIT.find((d) => d.name === name && (d.version ?? 1) === Number(v)) as { size?: { box: number[] }; make?: { args?: unknown } } | undefined; };
const places = (v: unknown, out: Op[] = []): Op[] => {
  if (Array.isArray(v)) for (const x of v) places(x, out);
  else if (v && typeof v === 'object') { if ((v as Op).op === 'place') out.push(v as Op); for (const x of Object.values(v)) places(x, out); }
  return out;
};
const corners = (c: V, hx: number, hz: number, yaw: number): V[] => { const cs = Math.cos(yaw), sn = Math.sin(yaw); return ([[hx, hz], [-hx, hz], [-hx, -hz], [hx, -hz]] as V[]).map(([x, z]) => [c[0] + x * cs + z * sn, c[1] - x * sn + z * cs]); };
/** How deep two rectangles stand in one another: the least overlap over their four edge directions (negative: apart). */
const depth = (a: V[], b: V[]): number => {
  let least = Infinity;
  for (const q of [a, b]) for (const i of [0, 1]) {
    const e = [q[i + 1][0] - q[i][0], q[i + 1][1] - q[i][1]], l = Math.hypot(e[0], e[1]) || 1, n = [e[0] / l, e[1] / l];
    const pa = a.map((p) => p[0] * n[0] + p[1] * n[1]), pb = b.map((p) => p[0] * n[0] + p[1] * n[1]);
    least = Math.min(least, Math.min(Math.max(...pa), Math.max(...pb)) - Math.max(Math.min(...pa), Math.min(...pb)));
  }
  return least;
};

test("#8883: upstairs in Eden's storeyed cottages no piece of furniture stands in another", () => {
  const ops = places(JSON.parse(readFileSync(TEMPLATE, 'utf8')));
  const found: string[] = [];
  let houses = 0, pieces = 0;
  for (const h of ops) {
    if (!h.def?.startsWith('core/cottage@') || ((h.params as { floors?: number } | undefined)?.floors ?? 1) < 2) continue;
    houses++;
    const upstairs = new Set(buildingPhysics(h.params as never, def(h.def)!.make!.args as never).rooms.filter((r) => r.floor >= 1).map((r) => r.id));
    const placed: { name: string; slot: string; poly: V[]; y0: number; y1: number }[] = [];
    for (const f of ops) {
      if (f.in?.parent !== h.name || !upstairs.has(f.in.slot) || f.def?.startsWith('core/rug@')) continue;
      const box = def(f.def!)?.size?.box;
      assert.ok(box, `${h.name}: ${f.def} has a size`);
      const p = f.p ?? [0, 0, 0], y0 = p[1] ?? 0, y1 = y0 + box[1];
      const poly = corners([p[0], p[2]], (box[0] * (f.params?.sx ?? 1)) / 2, (box[2] * (f.params?.sz ?? 1)) / 2, f.r ?? 0);
      pieces++;
      for (const o of placed) {
        if (o.slot !== f.in.slot || Math.min(o.y1, y1) - Math.max(o.y0, y0) <= 0.05) continue;
        const d = depth(poly, o.poly);
        if (d > SLACK) found.push(`${h.name} ${f.in.slot}: ${f.name} stands ${Math.round(d * 1000)} mm in ${o.name}`);
      }
      placed.push({ name: f.name!, slot: f.in.slot, poly, y0, y1 });
    }
  }
  assert.ok(houses >= 36 && pieces >= 200, `${houses} storeyed cottages, ${pieces} pieces upstairs`);
  assert.deepEqual(found, []);
});

// #8950: no wardrobe upstairs stands in front of a window. A window's floor is its width along the wall and 0.5 m from
// the wall's middle into the room; a wardrobe standing on any of it hides part of the window. Before, 16 did, in 15
// storeyed cottages: each is moved to the blank wall of its room nearest it where it fits clear of the windows, the doors,
// the stairs and the room's other pieces.
test("#8950: upstairs in Eden's storeyed cottages no wardrobe stands in front of a window", () => {
  const ops = places(JSON.parse(readFileSync(TEMPLATE, 'utf8')));
  const found: string[] = [];
  let wardrobes = 0;
  for (const h of ops) {
    if (!h.def?.startsWith('core/cottage@') || ((h.params as { floors?: number } | undefined)?.floors ?? 1) < 2) continue;
    const b = buildingPhysics(h.params as never, def(h.def)!.make!.args as never);
    for (const room of b.rooms!.filter((r) => r.floor >= 1)) {
      const windows = b.openings!.filter((o) => o.kind === 'window' && o.level === room.floor);
      for (const f of ops) {
        if (f.in?.parent !== h.name || f.in.slot !== room.id || !f.def?.startsWith('core/wardrobe@')) continue;
        wardrobes++;
        const box = def(f.def)!.size!.box, p = f.p ?? [0, 0, 0];
        const poly = corners([room.origin[0] + p[0], room.origin[1] + p[2]], box[0] / 2, box[2] / 2, f.r ?? 0);
        for (const o of windows) {
          if (depth(poly, corners(o.at as V, o.width / 2, 0.5, o.yaw)) > 0) found.push(`${h.name} ${room.id}: ${f.name} before ${o.id}`);
        }
      }
    }
  }
  assert.ok(wardrobes >= 50, `${wardrobes} wardrobes upstairs`);
  assert.deepEqual(found, []);
});
