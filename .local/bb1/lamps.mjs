#!/usr/bin/env node
// Trial, never merged: the facts of two throwaway worlds, Bombay Beach as the template is (a) and the same with street lamps
// and a place named "The Camp" (b). Their exports are what tools/worlds/extend/extend.mjs makes a file of the lamps from.
//   node .local/bb1/lamps.mjs <a new folder>
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { worldOf } from '../../tools/launch-video/scene.mjs';
import * as L from '../../tools/worlds/bombay-beach/layout.mjs';
const out = resolve(process.argv[2] ?? ''); if (!process.argv[2] || existsSync(out)) { console.error('lamps.mjs <a new folder>'); process.exit(2); }
const r2 = (v) => +v.toFixed(2), lamps = [], lamp = (why, x, z) => lamps.push({ why, p: [r2(x), r2(z)] });
// as they were in the first night pictures: Avenue D both sides in turn, clear of its crossings; the inn, the café, both halts, the camp's stop
const D = L.avenueX('d'), A = L.avenueX('a'), cross = [...L.STREETS.map(([id]) => L.streetZ(id)), 872, 976];
for (let z = 845, k = 0; z < 1410; z += 45, k++) { let at = z; while (cross.some((c) => Math.abs(c - at) < 9)) at += 3; lamp('Avenue D', D + (k % 2 ? 5.6 : -5.6), at); }
for (const z of [856, 880, 908, 990, 1010]) lamp('the inn and Avenue A', -1864.4, z);
for (const x of [-1556, -1534]) lamp('the café', x, 930.8);
for (const h of L.HALTS) lamp(`halt ${h.id}`, h.at[0] + h.dir[0] * 4, h.at[1] + h.dir[1] * 4);
const stop = L.STOPS.find((s) => s.id === 'camp'); lamp('bus stop camp', stop.at[0] + stop.dir[0] * 4, stop.at[1] + stop.dir[1] * 4);
// the camp, where the real one has room: the road's start, the porch, between the trailers, the toilets
lamp('road start', -38.63, 34.87); lamp('porch', 10, -9); lamp('trailers', 3, -49); lamp('toilets', -53, -33);
// more: the car, both turn-offs from the highway, the way in along Avenue A, the street from there to the café
lamp('the car', -46, 19.5); lamp('turn-off camp', -470, -605.7); lamp('turn-off town', -1863.5, 463);
for (const [x, z] of [[-1879, 545], [A + 5.6, 630], [A - 5.6, 715], [A + 5.6, 800]]) lamp('the way in, Avenue A', x, z);
for (const x of [-1790, -1650]) lamp('2nd Street', x, L.streetZ('2nd') + 5.8);
const zone = { op: 'place', def: 'core/zone@1', name: 'camp', shape: { area: [[-230, -215], [165, -215], [165, 85], [-230, 85]] }, params: { use: 'residential' },
  about: { title: 'The Camp', what: 'The Mars College camp: its buildings, trailers and workshops, and the ring of tyres.', aliases: ['camp', 'the camp', 'Mars College'], kind: 'camp', role: 'district', salience: 3 } };
const base = { template: 'worlds/templates/mars-bombay-beach.json', map: 'content/worlds/mars/map.json' };
for (const [n, more] of [['a', { rows: [], add: [] }], ['b', { rows: [{ def: 'core/lamp-post@1', entry: 'eden:lamp_post', forms: 'base', state: { on: { from: 'on' } } }], add: [...lamps.map((l) => ({ op: 'place', def: 'core/lamp-post@1', p: l.p, r: 0 })), zone] }]]) {
  mkdirSync(join(out, n), { recursive: true }); const { facts } = worldOf({ ...base, ...more }, join(out, n, 'work'));
  const text = readFileSync(facts, 'utf8'), full = JSON.stringify(JSON.parse(text).template.path); writeFileSync(join(out, n, 'facts.json'), text.split(full).join(JSON.stringify(base.template)));
  const f = JSON.parse(text); console.log(n, f.things.length, 'things', f.places.length, 'places', f.things.filter((t) => /lamp-post/.test(t.def)).length, 'lamps');
}
writeFileSync(join(out, 'about.json'), JSON.stringify({ lamps, zone }, null, 1)); console.log(lamps.length, 'lamps:', Object.entries(Object.groupBy(lamps, (l) => l.why)).map(([w, a]) => `${w} ${a.length}`).join(', '));
