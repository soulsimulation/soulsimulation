// TRIAL, never merged (#7794): four real clients with fake minds build a one-floor bay off camera and take it down again,
// one join each; the page is recorded at real speed in two takes, the sheets, then the beams and frames to the empty ground.
//   node film-down.mjs --repo <checkout> --out <folder> [--turns <folder of two-turns.mjs>] [--window <owner-window.mjs>] [--stub] [--leave]
// --leave: one of the two who hold a frame asks to leave while the second beam is in the other two's hands (first run
//   node site-leave.mjs <checkout>). It goes on holding until the last beam is out, steps clear, and three finish.
// --stub: no browser and no turn; the takes are only timed. The browser's turn is asked for once the bay stands.
import { mkdir, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
import { parseArgs } from 'node:util';

const { values: o } = parseArgs({ options: { repo: { type: 'string' }, out: { type: 'string' }, turns: { type: 'string' }, window: { type: 'string' }, stub: { type: 'boolean', default: false }, leave: { type: 'boolean', default: false } } });
const from = file => import(pathToFileURL(join(resolve(o.repo), file)).href), W = 1920, H = 1080;
const { rehearseLocal } = await from('tools/playtest/rack-bay/site.mjs');
const { moveOf } = await from('tools/playtest/rack-bay/film.mjs');
const { cameraShot } = await from('tools/launch-video/scene.mjs');
const { launchArgs } = await from('tools/playtest/lib/platform.mjs');
const { capture } = o.stub ? { capture: async ({ until, onPlay, seconds }) => { await sleep(15_000); onPlay(null); await Promise.race([until, sleep(seconds * 1000)]); return { stub: true }; } } : await from('tools/launch-video/capture.mjs');
process.env.LV_CHROME_ARGS ??= launchArgs().args.join(' ');

// Seconds are counted from the moment the take-down is opened; a take rolls about 15 s after it is started.
const SHEETS = '17,2.6,16/7.6,1.4,9.2/36', BEAMS = '13.8,2.4,9.5/4.8,1.3,6.6/42', FRAMES = '12.5,2.3,0.5/5.2,1.3,6.8/42';
const TAKES = [
  { name: 'sheets', at: 0, till: 68, camera: [SHEETS] },
  { name: 'beams-frames', at: 160, till: null, camera: [`${BEAMS}@0`, `${BEAMS}@62`, `${FRAMES}@78`] },
];
const TAIL_MS = 5000, MOST_S = 300;
await mkdir(o.out, { recursive: true });
let opened, page, release = () => {}, closed = false;
const s = () => +((Date.now() - opened) / 1000).toFixed(1), say = (what, facts = {}) => console.log('FILM ' + JSON.stringify({ what, s: opened ? s() : null, ...facts }));
const running = [];
const roll = take => {
  let end; const until = new Promise(done => { end = done; });
  const url = new URL(page); url.searchParams.set('weather', 'clear');
  const film = capture({ url: url.href, out: resolve(o.out, `${take.name}.mp4`), size: `${W}x${H}`, hour: '15:00', fps: 60, mbps: 40, preset: 'veryfast', log: () => {},
    seconds: MOST_S, shot: cameraShot(moveOf(take.camera), MOST_S, W / H), until, onPlay: () => { take.rolled = s(); say('rolls', { take: take.name }); } })
    .then(clip => ({ take: take.name, rolled: take.rolled, frames: clip.pacing?.frames, fps: clip.pacing?.fps, ms: clip.pacing?.ms, over25ms: clip.pacing?.over25ms, black: clip.blackFrames, gpu: clip.gpu, pageErrors: clip.pageErrors?.length }),
      error => ({ take: take.name, rolled: take.rolled, failed: String(error.message ?? error).split('\n')[0].replaceAll(process.cwd(), '.') }));
  running.push(film);
  return { end, film };
};
// Who holds what stands is read from where everybody is: the two who have not moved while a beam is in the others' hands.
async function oneLeaves({ site, seats, leaves, describe, clientId }) {
  const look = async () => new Map((await describe()).nodes.map(n => [clientId(n.id), n]));
  const beams = Object.keys(site.stock).filter(name => name.startsWith('beam')).map(name => site.stock[name]);
  const inHand = at => { const ground = clientId(at.get(site.planId).parent), out = beams.filter(b => clientId(at.get(b).parent) !== site.planId);
    return out.length > 1 ? out.find(b => clientId(at.get(b).parent) !== ground) : undefined; };
  const feet = (at, i) => at.get(clientId(seats[i].body)).at, far = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2]);
  for (; !closed; await sleep(500)) {
    const was = await look(), beam = inHand(was);
    if (!beam) continue;
    await sleep(3000);
    const is = await look();
    if (inHand(is) !== beam) continue;
    const still = [1, 2, 3, 4].filter(i => far(feet(was, i), feet(is, i)) < 0.05);
    say('who stands still while a beam is in hand', { still });
    if (still.length !== 2) continue;
    const i = still[0], from = feet(is, i);
    say('one asks to leave', { seat: i });
    const answer = await leaves(i);
    say('its leave is answered', { seat: i, ok: answer?.ok, pending: answer?.pending, code: answer?.code });
    for (; !closed; await sleep(500)) if (far(feet(await look(), i), from) > 0.3) return say('the one who left steps clear', { seat: i });
  }
}
let last;
const result = await rehearseLocal({ plan: 'mars:deck_single', takeDown: true,
  onError: e => console.error('FAILED', e.step ?? '', e.detail ?? '', String(e.message ?? e).split('\n')[0]),
  onReady({ page: p }) { page = p; },
  async onTakeDown(world) {
    if (!o.stub) {
      if (o.window) await (await import(pathToFileURL(resolve(o.window)).href)).untilClosed(text => say(text));
      release = await (await import(pathToFileURL(join(resolve(o.turns), 'two-turns.mjs')).href)).alone({ say: text => say(String(text)) });
    }
    opened = Date.now(); say('the take-down opens');
    if (o.leave) running.push(oneLeaves(world).then(() => null, error => { say('the leave failed', { why: String(error.message ?? error).split('\n')[0] }); return { take: 'leave', failed: 'leave' }; }));
    for (const take of TAKES) (async () => {
      await sleep(take.at * 1000); if (closed) return;
      const { end } = roll(take); say('starts', { take: take.name });
      if (take.till) { await sleep((take.till - take.at) * 1000); end(); } else last = end;
    })();
  },
  async onDown() { say('all parts are down'); await sleep(TAIL_MS); closed = true; last?.(); await Promise.all(running); say('the takes are written'); release(); release = () => {}; },
}).catch(e => ({ ok: false, thrown: String(e.step ?? e.message ?? e).split('\n')[0] }));
closed = true; last?.();
const films = (await Promise.all(running)).filter(Boolean); release();
await writeFile(join(o.out, 'run.json'), JSON.stringify({ result, films }, null, 1));
console.log('FILM ' + JSON.stringify({ ok: result.ok, down: result.down, failed: result.failed ?? result.thrown, films }));
process.exit(result.ok && films.length === TAKES.length && films.every(f => !f.failed) ? 0 : 1);
