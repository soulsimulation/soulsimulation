// Trial only (#9493): films a load that hangs in the air coming down, on the page as a viewer has it, live.
//   node .github/trial/film.mjs <out dir>
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { capture } from '../../tools/launch-video/capture.mjs';

const out = resolve(process.argv[2]), hoist = join(out, 'hoist'), dir = resolve('.local/film');
mkdirSync(out, { recursive: true }); mkdirSync(dir, { recursive: true });
process.env.TRIAL_HOIST = hoist;
process.env.WORLDD_TEST_SEARCH_MS = '6000';
const log = (s) => console.error(`film: ${new Date().toISOString().slice(11, 23)} ${s}`);
const page = await startOldPage({ template: 'worlds/templates/mars-camp.json', dir, timeoutMs: 600_000, log });
let code = 0;
try {
  const url = `${page.page}${page.page.includes('?') ? '&' : '?'}post=0&eye=3.5,2.6,27&at=-2,1.0,22.3&quality=${process.env.FILM_QUALITY ?? 'phone'}`;
  const r = await capture({ url, out: join(out, 'down.mp4'), seconds: 24, size: '640x360', fps: 30, hour: '12:00', settle: 10, preset: 'veryfast', log,
    onPlay: (p) => { setTimeout(() => { writeFileSync(hoist, '-2000 22300 1500'); log('hoisted'); }, 2000); } });
  log(JSON.stringify({ gpu: r.gpu, seconds: r.seconds, size: r.size, black: r.blackFrames, errors: r.pageErrors, pacing: r.pacing }).slice(0, 900));
} catch (e) { code = 1; log(e.stack); }
await page.stop();
process.exit(code);
