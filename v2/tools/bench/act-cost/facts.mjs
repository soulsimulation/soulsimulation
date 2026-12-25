#!/usr/bin/env node
// A template's facts with one stool for each Soul of the bench beside this (main.rs): each on flat open ground, clear of
// everything solid, the nearest to where Souls arrive first, 3 m by 5 m apart.
//
//   node v2/tools/bench/act-cost/facts.mjs --template worlds/templates/eden-2026.json [--map content/worlds/eden/map.json]
//        --stools 100 --out <facts.json> --spots <spots.json>
//
// The files are generated: under an ignored folder, never committed.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';

const REPO = resolve(import.meta.dirname, '../../../..');
const opt = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i > 0 ? process.argv[i + 1] : d; };
const out = resolve(opt('out')), many = Number(opt('stools', 100)), map = opt('map', '');
mkdirSync(dirname(out), { recursive: true });
execFileSync(process.execPath, ['--max-old-space-size=16000', join(REPO, 'v2/tools/import-eden/export/export.ts'), '--template', resolve(REPO, opt('template')), ...(map ? ['--map', resolve(REPO, map)] : []), '--out', out], { cwd: REPO, stdio: ['ignore', 'ignore', 'inherit'] });
const facts = JSON.parse(readFileSync(out, 'utf8'));

// What a spot keeps clear of: each solid part's own circle; a building's whole circle, so that no stool stands indoors.
const solid = facts.things.filter((t) => t.world).flatMap((t) => {
  const [x, , z, yaw] = t.world, a = ((yaw ?? 0) / 1000) * (Math.PI / 180), scale = (t.scale_ppm ?? 1e6) / 1e6, parts = t.solids ?? [];
  const on = (y) => parts.map(([px, pz, hx, hz]) => ({ x: x + scale * (px * Math.cos(y) + pz * Math.sin(y)), z: z + scale * (pz * Math.cos(y) - px * Math.sin(y)), r: scale * Math.hypot(hx, hz) }));
  // the yaw's sense is not read: a part stands clear on either side
  const sides = [a, -a].map(on);
  if (!t.rooms?.length && !t.floors?.length) return sides.flat();
  return sides.map((all) => {
    if (!all.length) return { x, z, r: scale * 3000 };
    // a thing's parts may lie far from its own point: the circle is about the parts
    const mid = (k) => (Math.min(...all.map((q) => q[k])) + Math.max(...all.map((q) => q[k]))) / 2, c = { x: mid('x'), z: mid('z') };
    return { ...c, r: Math.max(scale * 3000, ...all.map((q) => Math.hypot(q.x - c.x, q.z - c.z) + q.r)) };
  });
});
const m = facts.ground.tileM * 1000, tiles = new Map(facts.ground.tiles.map((t) => [`${t.tx},${t.tz}`, Buffer.from(t.heights, 'base64')]));
/** The ground's height at (x, z) mm where the cell round it is level to `most` mm, else null. */
function level(x, z, most) {
  const tx = Math.floor(x / m), tz = Math.floor(z / m), b = tiles.get(`${tx},${tz}`);
  if (!b) return null;
  const n = Math.round(Math.sqrt(b.length / 4)) - 1, u = ((x - tx * m) * n) / m, v = ((z - tz * m) * n) / m, i = Math.min(n - 1, Math.floor(u)), j = Math.min(n - 1, Math.floor(v));
  const at = (p, q) => b.readInt32LE(4 * (q * (n + 1) + p)), h = [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)], [f, g] = [u - i, v - j];
  return Math.max(...h) - Math.min(...h) > most ? null : Math.round(h[0] * (1 - f) * (1 - g) + h[1] * f * (1 - g) + h[2] * (1 - f) * g + h[3] * f * g);
}
const spots = [];
for (let x = -90_000; x <= 90_000; x += 3000) for (let z = -90_000; z <= 90_000; z += 5000) spots.push([x + 500, z + 500]);
const clear = spots.sort((p, q) => Math.hypot(...p) - Math.hypot(...q) || p[0] - q[0] || p[1] - q[1])
  .filter(([x, z]) => Math.hypot(x, z) > 4000 && solid.every((s) => Math.hypot(s.x - x, s.z - z) > s.r + 1900));
const flat = (most) => clear.filter(([x, z]) => [[0, 0], [900, 700], [-900, 700]].every(([a, b]) => level(x + a, z + b, most) !== null)).slice(0, many);
// The flattest ground there is enough of.
const most = [0, 20, 60, 150].find((n) => flat(n).length >= many), chosen = flat(most ?? 150);
if (chosen.length < many) throw new Error(`only ${chosen.length} clear spots for ${many} stools`);

const ref = facts.kinds.find((k) => k.name === 'eden:stool')?.ref ?? 'act-stool@1';
if (ref === 'act-stool@1') facts.kinds.push({ ref, hash: 'c2'.repeat(32), name: 'eden:stool', form: 'point' });
chosen.forEach(([x, z], k) => {
  const at = [x, level(x, z, most), z, 0], id = `act-stool-${k}`;
  facts.things.push({ id, def: ref, ref, parent: null, pose: at, world: at, scale_ppm: 1_000_000, name: id, entry: 'eden:stool', solids: [[0, 0, 180, 180, 0, 0, 675]] });
});
writeFileSync(out, JSON.stringify(facts));
writeFileSync(resolve(opt('spots')), JSON.stringify(chosen));
console.log(JSON.stringify({ things: facts.things.length, kinds: facts.kinds.length, tiles: facts.ground.tiles.length, farthestM: Math.round(Math.hypot(...chosen.at(-1)) / 1000), stoolKind: ref, levelMm: most }));
