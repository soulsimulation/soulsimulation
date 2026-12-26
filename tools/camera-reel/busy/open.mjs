// busy/open.mjs — opens a recording in the page's own replay (#10942): the recorded world is served again from a copy,
// the page is sent back to moments of it, and a short clip of each is left to look at.
//
//   node tools/camera-reel/busy/open.mjs <recording folder> --out <folder> [--at 60,900,1500] [--seconds 3]
//
// Seconds count from the timetable's zero (cast.json `from_us`); without --at, the middles of the two largest groups in
// happened.json. The camera is the page's wide on the place of the largest group at that time. Needs a browser and the
// built page (v2/tools/dev/run.sh builds it unless V2_WEB names one). The recording itself is not touched.
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { startWorld, stopWorld } from '../../playtest/arena/new-engine/world.mjs';
import { recordSpan } from '../../launch-video/scene.mjs';

const dir = resolve(process.argv[2] ?? ''), arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i >= 0 ? process.argv[i + 1] : d; };
const read = (f) => JSON.parse(readFileSync(join(dir, f), 'utf8')), cast = read('cast.json'), out = resolve(arg('out', join(dir, 'opened'))), seconds = Number(arg('seconds', 3));
const groups = read('happened.json').happened.filter((h) => h.where && ['activity', 'carry', 'talk'].includes(h.kind)).sort((a, b) => b.how_many - a.how_many);
const times = arg('at') ? arg('at').split(',').map(Number) : groups.slice(0, 2).map((h) => Math.round((h.from + h.to) / 2));
const home = mkdtempSync(join(tmpdir(), 'busy-open-'));
let world = null, bad = 0;
try {
  cpSync(join(dir, 'world'), join(home, 'world'), { recursive: true });
  mkdirSync(out, { recursive: true });
  world = await startWorld({ dir: join(home, 'world'), history: true, log: join(out, 'run.log') });
  for (const s of times) {
    const near = groups.find((h) => h.from <= s && h.to >= s) ?? groups[0], fromUs = cast.from_us + s * 1e6, clip = join(out, `at-${s}s.mp4`);
    const r = await recordSpan({ page: world.page, fromUs, toUs: fromUs + seconds * 1e6, camera: `wide:${near.where.join(',')}`, out: clip, log: (m) => console.log(m) });
    if (r.pageErrors?.length) bad++;
    console.log(JSON.stringify({ at: s, clip, looks_at: `${near.what}: ${near.who.join(', ')}`, black: r.blackFrames, errors: r.pageErrors }));
  }
} finally { if (world) await stopWorld(world); rmSync(home, { recursive: true, force: true }); }
process.exit(bad ? 1 : 0);
