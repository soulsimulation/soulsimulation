// The shore of Bombay Beach goes on past the edge of the page's own ground without a step (#10681). Inside, the water is seen where the ground has sunk
// to its level; past the edge no such bed is drawn and it is seen from its outline on. Judged from the template, by the ground's own height rule.
// Offline: no world, no network.
import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { heightAt } from '../../packages/ground/src/index.ts';
import * as L from '../worlds/bombay-beach/layout.mjs';

const ops = JSON.parse(readFileSync(new URL('../../worlds/templates/mars-bombay-beach.json', import.meta.url), 'utf8')).batches.flatMap((b) => b.ops);
const placed = (name) => ops.find((o) => o.op === 'place' && o.name === name), bed = placed('salton-sea-bed'), lake = placed('salton-sea'), far = ops.find((o) => o.params?.sea?.wet);
const ground = { schema: 'ground/1', base: 0, extent: L.STAGES[L.STAGE], waters: [], landforms: [
  { id: 'bed', kind: 'carve', area: bed.shape.area, bed: bed.params.height, edge: bed.params.edge },
  { id: 'lake', kind: 'carve', area: lake.shape.area, bed: lake.params.level - lake.params.depth, edge: lake.params.edge }] };
/** Where a line running west to east lies at `x`. */
const at = (line, x) => { for (let i = 1; i < line.length; i++) { const [a, b] = [line[i - 1], line[i]]; if (a[0] <= x && b[0] >= x && b[0] > a[0]) return a[1] + ((b[1] - a[1]) * (x - a[0])) / (b[0] - a[0]); } throw new Error(`no shore at ${x}`); };
const [west, , east] = L.DRAWN, inside = (x) => x > west && x < east;
/** Where the water is seen to begin at `x`, coming from the land. */
const seen = (x) => { const outline = at(L.WATERLINE, x); if (!inside(x)) return outline; let z = outline - 12; while (heightAt(ground, x, z) > L.SEA_LEVEL && z < outline + 12) z += 0.05; return Math.max(z, outline); };

test('the water does not step where the page’s own ground ends, nor within 150 m of it', () => {
  for (const e of [west, east]) {
    const a = seen(e - 0.01), b = seen(e + 0.01); assert.ok(Math.abs(a - b) < 0.5, `a step of ${Math.abs(a - b).toFixed(2)} m at x ${e}`);
    for (let x = e - 150; x < e + 150; x += 1) { const from = seen(x) - at(L.COAST, x), to = seen(x + 1) - at(L.COAST, x + 1); assert.ok(Math.abs(to - from) < 0.5, `${from.toFixed(2)} m past the shore's line at x ${x}, ${to.toFixed(2)} m a metre on`); }
  }
});
test('the lake and the far sea have one outline, and the far land leaves it where it is', () => {
  const sea = far.params.sea.pts.map(([x, z]) => [x + (far.shape?.at?.[0] ?? 0), z]);
  for (let x = west - 80; x <= east + 80; x += 10) assert.ok(Math.abs(at(lake.shape.area, x) - at(L.WATERLINE, x)) < 0.6, `the lake at ${x}`);
  assert.ok(sea.length > L.WATERLINE.length);
  // as roundPast in gen-mesh/beyond.ts smooths what lies past the edge
  const past = ([x]) => Math.max(west - x, 0, x - east), give = L.WATERLINE.map((p, i, all) => (i && i < all.length - 1 ? 0.5 * Math.min(1, past(p) / 150) : 0)); let now = L.WATERLINE;
  for (let pass = 0; pass < 60; pass++) now = now.map((p, i) => (give[i] ? p.map((v, j) => v + ((now[i - 1][j] + now[i + 1][j]) / 2 - v) * give[i]) : p));
  for (let x = west - 170; x <= east + 170; x += 10) assert.ok(Math.abs(at(now, x) - at(L.WATERLINE, x)) < 1, `${(at(now, x) - at(L.WATERLINE, x)).toFixed(2)} m at ${x}`);
});
