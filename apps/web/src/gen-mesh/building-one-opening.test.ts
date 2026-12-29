// #11801: a library house whose creator changed one opening is dressed as before everywhere else: the shutters and flower boxes of the
// others, its facade and its roof stay (node --test apps/web/src/gen-mesh/building-one-opening.test.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { coreLibrary } from '@souls/world-compiler';
import { GENERATORS, type Value } from '@souls/generators';
import { buildingLayout } from '../../../../packages/generators/src/building.ts';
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
