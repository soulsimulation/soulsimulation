#!/usr/bin/env node
// Trial, never merged: the facts of a Bombay Beach with one open car, from the repository's own template.
//   node .local/bb1/make.mjs <out folder>   -> facts.json, entry.json, made.json (what was added, and the facts' hash)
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
const { facts } = worldOf(made, join(out, 'work'));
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
