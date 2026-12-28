// The welcome sign at the turnoff to Bombay Beach (#10681), counted from the template's numbers: it stands beside both roads,
// faces the highway, and the whole corner stays light to draw. Offline: no world, no network.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { kitArgs, kitShapeTriangles } from '../../packages/generators/src/kit.ts';
import { expandKitProgram } from '../../packages/generators/src/kit-program.ts';
import { KINDS } from '../worlds/bombay-beach/kinds.mjs';
import * as L from '../worlds/bombay-beach/layout.mjs';
import { lights } from '../worlds/bombay-beach/lights.mjs';
import { WELCOME } from '../worlds/bombay-beach/town.mjs';

const CORNER = ['welcome-board', 'aloe-bed', 'young-fan-palm', 'log-edging'], kind = (name) => KINDS.find((d) => d.name === name);
const shapes = (name) => { const d = kind(name); return expandKitProgram(d.make.args, Object.fromEntries(Object.entries(d.params).map(([k, v]) => [k, v.default]))).shapes; };
const from = (line, [x, z]) => Math.min(...line.slice(1).map((b, i) => { const a = line[i], d = [b[0] - a[0], b[1] - a[1]], t = Math.max(0, Math.min(1, ((x - a[0]) * d[0] + (z - a[1]) * d[1]) / (d[0] ** 2 + d[1] ** 2))); return Math.hypot(x - a[0] - d[0] * t, z - a[1] - d[1] * t); }));
/** Where every shape of the corner stands in the world, metres. */
const put = (name, [x, z], yaw, s = 1) => shapes(name).map(({ at: [a, , b] }) => [x + s * (a * Math.cos(yaw) + b * Math.sin(yaw)), z + s * (-a * Math.sin(yaw) + b * Math.cos(yaw))]);
const corner = [...put('welcome-board', WELCOME.at, WELCOME.yaw), ...put('young-fan-palm', WELCOME.palm, 0.6), ...put('log-edging', WELCOME.edging, WELCOME.yaw), ...WELCOME.aloes.flatMap(([p, r, s]) => put('aloe-bed', p, r, s))];

test('the sign stands south-west of the turnoff, a metre and more off both roads, and looks at the highway', () => {
  for (const p of corner) { assert.ok(from(L.HIGHWAY, p) > L.WIDTH.highway / 2 + 1, `highway: ${p}`); assert.ok(from(L.ENTRY, p) > L.WIDTH.street / 2 + 1, `avenue: ${p}`); }
  const [x, z] = L.ENTRY.at(-1); assert.ok(WELCOME.at[0] < x && WELCOME.at[1] > z);
  const ahead = [WELCOME.at[0] + 10 * Math.sin(WELCOME.yaw), WELCOME.at[1] + 10 * Math.cos(WELCOME.yaw)];
  assert.ok(Math.abs(from(L.HIGHWAY, WELCOME.at) - from(L.HIGHWAY, ahead) - 10) < 0.01, 'square to the highway');
});

test('its kinds pass the kit’s own check, and the corner has fewer than 25,000 triangles', () => {
  for (const name of CORNER) { const r = kitArgs.safeParse(kind(name).make.args); assert.ok(r.success, `${name}: ${r.error?.message}`); }
  const tris = (name) => shapes(name).reduce((n, s) => n + kitShapeTriangles(s, 0, 2), 0), all = CORNER.reduce((n, name) => n + tris(name) * (name === 'aloe-bed' ? WELCOME.aloes.length : 1), 0);
  assert.ok(all < 25_000, `${all}`);
});

test('a letter for each letter of its words, on the board', () => {
  const letters = kind('welcome-board').make.args.shapes.filter((s) => s.tint === 'letter');
  assert.equal(letters.length, 'WELCOMETOBOMBAYBEACH'.length);
  for (const { at, polygon } of letters) for (const [a, b] of polygon) { assert.ok(Math.abs(at[0] + a) < 1.2, `${at}`); assert.ok(at[1] - b > 1.38 && at[1] - b < 2.62, `${at}`); }
});

test('no street has a lamp: what gives light at night hangs at a home, the inn or the shop, well off every street', () => {
  const X = L.AVENUES.map(([id]) => L.avenueX(id)), Z = L.STREETS.map(([id]) => L.streetZ(id)), off = lights.map(({ p: [x, z] }) => Math.min(...X.map((a) => Math.abs(x - a)), ...Z.map((b) => Math.abs(z - b))));
  assert.ok(lights.length > 20); assert.ok(lights.every(({ def }) => /^(door-lamp(-white)?|tube-lamp|lit-arrow)@1$/.test(def)), lights.map(({ def }) => def).join()); assert.ok(Math.min(...off) > L.WIDTH.street / 2 + 2, `${Math.min(...off)}`);
  // and the whole template sets up no other lamp (the one of an indoor lounge is Mars College's own)
  const out = join(mkdtempSync(join(tmpdir(), 'bombay-')), 'world.json'); execFileSync(process.execPath, [fileURLToPath(new URL('../worlds/bombay-beach/build.mjs', import.meta.url)), '--stage', 'whole', '--out', out]);
  const all = JSON.parse(readFileSync(out, 'utf8')).batches.flatMap((b) => b.ops ?? b).filter(({ op, def }) => op === 'place' && /lamp|lantern|light|arrow/.test(def) && !def.startsWith('core/')); rmSync(dirname(out), { recursive: true });
  assert.deepEqual(all.map(({ def }) => def).sort(), lights.map(({ def }) => def).sort());
});
