// Today's Mars on a flat ground of any size: the committed template `worlds/templates/mars-two.json` with its ground's
// side set, exported to a world's facts (`worldd seed --facts`, `v2/tools/dev/run.sh --facts`).
//
//   node v2/tools/bench/large/facts.mjs --size 4000 [--layout camp|far] [--ground flat|rolling] [--out <file>]
//
//   camp  only what stands there today, in about 280 by 170 m round the middle
//   far   and one house near each corner, 40 m from both edges (`far-ne`, `far-nw`, `far-se`, `far-sw`): the ground is
//         walked over the whole square, as it is once a town lies kilometres from the camp or a creator has grown the
//         ground (`land extend`, `expand`)
//
//   rolling  the ground outside the camp rises and falls by up to 3 m, gently, in whole millimetres (today's Mars is
//         flat, and a flat ground packs to almost nothing)
//
// Metres. The facts are generated: under an ignored folder, never committed.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../../tools/lib/is-main.mjs';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '../../../..');
const TEMPLATE = 'worlds/templates/mars-two.json', MAP = 'content/worlds/mars/map.json';
/** How far a corner's house stands from both edges, metres. */
const IN = 40;

/** The corners' houses of a ground `size` metres a side: name → [x, z] in metres. North is less z. */
export const corners = (size) => { const c = size / 2 - IN; return { 'far-ne': [c, -c], 'far-nw': [-c, -c], 'far-se': [c, c], 'far-sw': [-c, c] }; };

/** The template on a ground `size` metres a side, laid out as `layout`. */
export function sized(template, size, layout) {
  if (!(size >= 400 && size <= 16_000)) throw new Error('--size: 400 to 16000 metres');
  if (!['camp', 'far'].includes(layout)) throw new Error('--layout: camp or far');
  const g = structuredClone(template);
  g.constants.extent = size;
  if (layout === 'far') g.batches.push({ note: 'a house near each corner', ops: Object.entries(corners(size)).map(([name, p]) => ({ op: 'place', def: 'core/house@5', name, p })) });
  return g;
}

/** How high the rolling ground lies at (x, z) metres, in millimetres: 0 within 250 m of the middle, whole from 400 m. */
export function rolling(x, z) {
  const far = Math.min(1, Math.max(0, (Math.hypot(x, z) - 250) / 150));
  return Math.round(far * (1500 * Math.sin(x / 97) * Math.cos(z / 131) + 900 * Math.sin((x + 2 * z) / 41) + 60 * Math.sin(x / 5.3 + z / 7.1))) || 0;
}
function roll(facts) {
  const m = facts.ground.tileM;
  for (const t of facts.ground.tiles) {
    const b = Buffer.from(t.heights, 'base64'), n = Math.round(Math.sqrt(b.length / 4)) - 1;
    for (let j = 0; j <= n; j++) for (let i = 0; i <= n; i++) b.writeInt32LE(rolling(t.tx * m + i * m / n, t.tz * m + j * m / n), 4 * (j * (n + 1) + i));
    t.heights = b.toString('base64');
  }
  return facts;
}

/** Writes the facts to `out`. → `out` */
export function makeFacts({ size, layout, ground = 'flat', out }) {
  if (!['flat', 'rolling'].includes(ground)) throw new Error('--ground: flat or rolling');
  mkdirSync(dirname(out), { recursive: true });
  const made = `${out}.template.json`;
  writeFileSync(made, JSON.stringify(sized(JSON.parse(readFileSync(join(REPO, TEMPLATE), 'utf8')), size, layout)));
  try { execFileSync(process.execPath, ['--max-old-space-size=16000', join(REPO, 'v2/tools/import-eden/export/export.ts'), '--template', made, '--map', join(REPO, MAP), '--out', out], { cwd: REPO, stdio: ['ignore', 'ignore', 'inherit'] }); }
  finally { rmSync(made, { force: true }); }
  if (ground === 'rolling') writeFileSync(out, JSON.stringify(roll(JSON.parse(readFileSync(out, 'utf8')))));
  return out;
}

if (isMain(import.meta.url)) {
  const opt = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i > 0 ? process.argv[i + 1] : d; };
  const size = Number(opt('size', 4000)), layout = opt('layout', 'far'), ground = opt('ground', 'flat');
  console.log(makeFacts({ size, layout, ground, out: resolve(opt('out', join(REPO, `.local/large/mars-${size}-${layout}${ground === 'flat' ? '' : `-${ground}`}.facts.json`))) }));
}
