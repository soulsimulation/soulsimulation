#!/usr/bin/env node
// Trial, never merged: the facts of a Bombay Beach with one open car, from the repository's own template.
//   node .local/bb1/make.mjs <out folder>   -> facts.json, entry.json, made.json (what was added, and the facts' hash)
//   node .local/bb1/make.mjs <out folder> night   -> the same with a place named "The Camp", street lamps and lit homes: a try, not what is online
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { worldOf } from '../../tools/launch-video/scene.mjs';
import * as L from '../../tools/worlds/bombay-beach/layout.mjs';

const out = resolve(process.argv[2] ?? '');
if (!process.argv[2] || existsSync(out)) { console.error('make.mjs <a new folder>'); process.exit(2); }
mkdirSync(out, { recursive: true });
// In the right-hand lane of the road out of the camp, 14 m along it, facing the way out.
const [a, b] = L.right(L.CAR_WAY.map(([x, z]) => [x, z]), 1.75), l = Math.hypot(b[0] - a[0], b[1] - a[1]);
const at = [a[0] + (b[0] - a[0]) * 14 / l, a[1] + (b[1] - a[1]) * 14 / l].map((v) => +v.toFixed(2));
const yaw = +Math.atan2(b[0] - a[0], b[1] - a[1]).toFixed(4);
const made = { template: 'worlds/templates/mars-bombay-beach.json', map: 'content/worlds/mars/map.json',
  rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }],
  add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: at, r: yaw }] };
const night = process.argv[3] === 'night', from = night ? evening(made) : made;
const { facts } = worldOf(from, join(out, 'work'));
// The facts name the file they were made from by its full path on this machine: the repository's own path instead, as the
// offered templates have it. So no machine's folders go into a world, and the same facts come out everywhere.
const text = readFileSync(facts, 'utf8'), full = JSON.stringify(JSON.parse(text).template.path), parts = text.split(full);
if (parts.length !== 2) { console.error('the template path is not there exactly once'); process.exit(1); }
writeFileSync(join(out, 'facts.json'), parts.join(JSON.stringify(made.template)));
writeFileSync(join(out, 'entry.json'), '[0, 0]\n');
const bytes = readFileSync(join(out, 'facts.json')), f = JSON.parse(bytes);
const cars = f.things.filter((t) => /open-car/.test(t.def ?? t.ref));
writeFileSync(join(out, 'made.json'), `${JSON.stringify({ ...made, stage: L.STAGE, things: f.things.length, places: f.places.length, cars, sha256: createHash('sha256').update(bytes).digest('hex'), bytes: bytes.length }, null, 1)}\n`);
console.log(readFileSync(join(out, 'made.json'), 'utf8'));
if (/"(?:\/(?:Users|home|private|tmp|root|data)\/|[A-Z]:\\)/.test(readFileSync(join(out, 'facts.json'), 'utf8'))) { console.error('a folder of this machine is in the facts'); process.exit(1); }
if (cars.length !== 1) { console.error('not exactly one car'); process.exit(1); }

/** The try: one named place round the camp, lamps of the library where people walk, and a light behind the panes of some homes. */
function evening(m) {
  const t = JSON.parse(readFileSync(m.template, 'utf8')), ops = t.batches.flatMap((b) => b.ops), homes = ['desert-trailer', 'desert-house'], r2 = (v) => +v.toFixed(2);
  for (const o of ops) {
    if (o.op === 'define' && homes.includes(o.def?.name)) {
      const a = o.def.make.args; o.def.params.light = { type: 'enum', values: ['off', 'on'], default: 'off' }; o.def.params.lit = { type: 'color', default: '#ffc878' };
      a.shapes = a.shapes.flatMap((s) => (s.tint === 'glass' ? [{ ...s, when: 'light=off' }, { ...s, tint: 'lit', glow: 0.6, when: 'light=on' }] : [s]));
    }
  }
  const all = ops.filter((o) => o.op === 'place' && homes.some((h) => o.def === `${h}@1`)); let lit = 0;
  all.forEach((o, i) => { if ((i * 7 + 3) % 20 < 9) { o.params = { ...o.params, light: 'on' }; lit++; } });
  const lamp = (x, z, yaw = 0) => ({ op: 'place', def: 'core/lamp-post@1', p: [r2(x), r2(z)], r: yaw }), add = [];
  // Avenue D, both sides in turn, clear of its crossings; then the inn, the café, the market, both halts and the camp
  const D = L.avenueX('d'), cross = [...L.STREETS.map(([id]) => L.streetZ(id)), 872, 976];
  for (let z = 845, k = 0; z < 1410; z += 45, k++) { let at = z; while (cross.some((c) => Math.abs(c - at) < 9)) at += 3; add.push(lamp(D + (k % 2 ? 5.6 : -5.6), at)); }
  for (const p of [[-1864.4, 856], [-1864.4, 880], [-1864.4, 908], [-1864.4, 990], [-1864.4, 1010], [-1556, 930.8], [-1534, 930.8]]) add.push(lamp(...p));
  for (const h of L.HALTS) add.push(lamp(h.at[0] + h.dir[0] * 4, h.at[1] + h.dir[1] * 4));
  const stop = L.STOPS.find((s) => s.id === 'camp'); add.push(lamp(stop.at[0] + stop.dir[0] * 4, stop.at[1] + stop.dir[1] * 4));
  for (const p of [[-38.63, 34.87], [8, -14], [-20, -30], [24, 16]]) add.push(lamp(...p));
  add.push({ op: 'place', def: 'core/zone@1', name: 'camp', shape: { area: [[-230, -215], [165, -215], [165, 85], [-230, 85]] }, params: { use: 'residential' },
    about: { title: 'The Camp', what: 'The Mars College camp: its domes, workshops and kitchen by the ring of tyres.', aliases: ['camp', 'the camp', 'Mars College'], kind: 'camp', role: 'district', salience: 3 } });
  writeFileSync(join(out, 'template.json'), JSON.stringify(t)); Object.assign(made, { try: { homes: all.length, lit, lamps: add.length - 1 }, zone: add.at(-1) });
  return { ...m, template: join(out, 'template.json'), rows: [...m.rows, { def: 'core/lamp-post@1', entry: 'eden:lamp_post', forms: 'base', state: { on: { from: 'on' } } }], add: [...m.add, ...add] };
}
