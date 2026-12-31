#!/usr/bin/env node
// One joined build filmed for a viewer (#6499): the same rehearsal as nightly.mjs (site.mjs `rehearseLocal`: a fresh
// local world, four real Soul clients with fake minds, one `join` and one `leave` each), its page recorded uncut at real
// speed by launch-video/capture.mjs, from ten seconds before the build opens to ten seconds after the last leave.
//
//   node tools/playtest/rack-bay/film.mjs --out <file.mp4> [--plan mars:deck_single] [--camera x,y,z/x,y,z/fov[@seconds] ...]
//        [--hour HH:MM] [--weather clear|world] [--size 1920x1080] [--fps 60] [--mbps 40] [--stills <folder> --cameras <a> --cameras <b>]
//
//   node tools/playtest/rack-bay/film.mjs --world <a world's page> --out <file.mp4> [--plan …] [--camera …] [--still 180]
//
// --world: nothing is started and nobody is driven. It films a staged world somebody else runs, at the address its page
// has, with nothing but what every visitor gets: the page, and the public stream beside it (observer/new-engine/
// stream.mjs), from which it reads the one build of the plan: opened, who is in it, the first part off the ground, each
// part placed, who has left. One JSON line each, with its second of the film. Open the build at `open now`. It ends ten
// seconds after the last member has left, or by itself, and says why: nothing began for --still seconds, everybody left,
// or, once the first part was lifted, a minute in which none was placed and nobody came or left. A move of the camera starts with the first part off the
// ground, not with the film. The checkout must be the release the world runs (its replica package reads the stream).
// The address is never printed: a staged world is unlisted (docs/release.md, "A world for a live sitting"). Never a
// public world.
//
// More than one --camera is one slow move: each is reached at its `@seconds` into the film, and the last is kept.
// --stills: no film; the staged site from each named camera, two seconds each, to choose a place from. It needs what
// arena/new-engine/old-page.mjs needs, and a graphics card for the full frame rate.
import { mkdir } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { parseArgs } from 'node:util';
import { isMain } from '../../lib/is-main.mjs';
import { capture } from '../../film/launch-video/capture.mjs';
import { cameraShot } from '../../film/launch-video/scene.mjs';
import { launchArgs } from '../lib/platform.mjs';
import { streamViewer, closeViewers } from '../observer/new-engine/stream.mjs';
import { rehearseLocal } from './site.mjs';
import { readPlan } from './v1-build-plan.mjs';

/** From the south-west: wide while the frames are fetched and raised (the stock and the four builders' first places are
 *  in the picture), then slowly nearer for the beams, the 2x4s and the sheets. */
export const CAMERA = ['-5.9,2.8,14.9/3.4,1.4,8.4/41@0', '-5.9,2.8,14.9/3.4,1.4,8.4/41@74', '-3.4,2.5,14.2/4.3,1.5,8.2/37@94'];
const LEAD_MS = 10_000, MOST_S = 900;
/** The builders stand back from the finished build, unasked, before the first is told to leave. */
const STAND_MS = 8000;
/** The first part leaves the ground about this far into a film of rehearseLocal, whose seconds CAMERA is in. */
const FIRST_LIFT_S = 16;

/** `x,y,z/x,y,z/fov`: where the camera stands, what it looks at (metres), its angle of view (degrees). */
export function cameraOf(text) {
  const [position, target, fov] = String(text).split('/').map(part => part.split(',').map(Number));
  if (position?.length !== 3 || target?.length !== 3 || fov?.length !== 1 || ![...position, ...target, ...fov].every(Number.isFinite) || !(fov[0] > 0)) {
    throw Error('a camera is x,y,z/x,y,z/fov');
  }
  return { position, target, fov: fov[0] };
}

/** One place, or a move through several, each `<camera>@<seconds into the film>`. */
export function moveOf(cameras) {
  if (cameras.length === 1) return { fixed: cameraOf(cameras[0].split('@')[0]) };
  const path = cameras.map(text => { const [pose, at] = text.split('@'); return { at: Number(at ?? NaN), ...cameraOf(pose) }; });
  if (!path.every((p, i) => p.at >= 0 && (i === 0 || p.at > path[i - 1].at))) throw Error('each camera of a move is <camera>@<seconds>, in order');
  return { path };
}

const plain = kind => String(kind ?? '').split('@')[0];
/** What everybody's copy of the world says of its one build of `plan`: `nodes` as the public stream gives them, by id.
 *  `lay` keeps where each part lay at first, across calls. → {plans, open, members, lifted, placed, parts} */
export function buildSeen(nodes, plan, lay = new Map()) {
  const { slots } = readPlan(plan), kinds = new Set(Object.values(slots).flatMap(slot => slot.kinds)), all = [...nodes.values()];
  const plans = all.filter(n => plain(n.kind) === plan), site = plans[0]?.id, here = all.filter(n => site && n.parent === site);
  const builds = here.filter(n => plain(n.kind).endsWith('_activity')).map(n => n.id);
  let lifted = false;
  for (const n of all.filter(n => kinds.has(plain(n.kind)))) {
    const at = [n.parent, n.slot, ...n.pos].join();
    if (!lay.has(n.id)) lay.set(n.id, at); else if (lay.get(n.id) !== at) lifted = true;
  }
  return { plans: plans.length, open: builds.length > 0, lifted, parts: Object.keys(slots).length,
    members: all.filter(n => n.links?.some(([type, end]) => type === 'souls:member' && builds.includes(end))).length,
    placed: here.filter(n => n.slot !== null && kinds.has(plain(n.kind))).length };
}

/** Follows the build until its film is over. `look()` answers as buildSeen; `tell(what, facts)` hears each change once.
 *  → `finished` (every part placed, everybody left), or why not: `not-opened`, `nobody-came`, `all-left`, `still` */
export async function followBuild({ look, tell, stillMs = 180_000, stoppedMs = 60_000, now = Date.now, wait = () => sleep(100) }) {
  let was = { open: false, members: 0, lifted: false, placed: 0 }, most = 0, changed = now();
  for (;; await wait()) {
    const is = look();
    if (is.open && !was.open) tell('opened');
    if (is.members !== was.members) tell(is.members > was.members ? 'joined' : 'left', { members: is.members });
    if (is.lifted && !was.lifted) tell('first part lifted', { members: is.members });
    if (is.placed !== was.placed) tell('placed', { placed: is.placed, of: is.parts });
    if (['open', 'members', 'lifted', 'placed'].some(k => is[k] !== was[k])) changed = now();
    most = Math.max(most, is.members); was = is;
    if (most && !is.members) return is.placed === is.parts ? 'finished' : 'all-left';
    if (now() - changed >= (is.lifted ? stoppedMs : stillMs)) return !is.open ? 'not-opened' : !most ? 'nobody-came' : 'still';
  }
}

/** The film of a world at its address (the head of this file). */
async function filmWorld({ world, plan, cameras, take, out, stillMs, say }) {
  const page = new URL(world), hidden = text => String(text).replaceAll(page.href, '<world>').replaceAll(page.host, '<site>').replaceAll(page.pathname, '/<world>/');
  let from, film, end;
  const tell = (what, facts = {}) => console.log(JSON.stringify({ film: what, ...(from ? { s: +((Date.now() - from) / 1000).toFixed(1) } : {}), ...facts }));
  try {
    const answer = await fetch(page, { signal: AbortSignal.timeout(30_000) });
    const stream = /"v2Stream"\s*:\s*"([^"]+)"/.exec(await answer.text())?.[1];
    if (!answer.ok || !stream) throw Error(`the page answered ${answer.status} and names ${stream ? 'a' : 'no'} stream`);
    const viewer = await streamViewer({ stream: new URL(stream, answer.url).href }), lay = new Map(), look = () => buildSeen(viewer.nodes, plan, lay);
    await viewer.until(() => look().plans, 60_000);
    const first = look();
    if (first.plans !== 1 || first.open || first.placed) throw Error(`the world must hold one untouched ${plan}: it shows ${JSON.stringify(first)}${viewer.errors.length ? `, ${viewer.errors.at(-1)}` : ''}`);
    const move = cameras.length > 1 ? cameras.map((c, i) => { const [pose, at] = c.split('@'); return `${pose}@${i ? Math.max(i / 100, Number(at) - FIRST_LIFT_S) : 0}`; }) : cameras;
    const until = new Promise(done => { end = done; });
    let shown, broke;
    await new Promise((play, stop) => {
      film = take(page.href, out, move, { seconds: Math.max(MOST_S, 1800), until, onPlay: p => { from = Date.now(); shown = p; play(); } });
      film.catch(error => { broke = error; stop(error); });
    });
    tell('recording');
    // the live track's clock is set back until the first part is off the ground, so a late builder is not filmed from close
    const still = move.length < 2 || move[0].split('@')[0] === move[1].split('@')[0];
    const again = () => still && shown.evaluate(() => { window.__soulsShot?.play(); }).catch(() => {});
    const holding = setInterval(again, 5000);
    try {
      await sleep(LEAD_MS);
      tell('open now');
      const over = await followBuild({ stillMs, look: () => { if (broke) throw broke; return look(); }, tell: (what, facts) => { if (what === 'first part lifted') { clearInterval(holding); again(); } tell(what, facts); } });
      tell(over, { streamErrors: viewer.errors.length });
      await sleep(LEAD_MS);
      end();
      const clip = await film;
      return { ok: over === 'finished', over, film: { frames: clip.pacing?.frames, fps: clip.pacing?.fps, ms: clip.pacing?.ms, over25ms: clip.pacing?.over25ms, gpu: clip.gpu, streams: clip.streams, pageErrors: clip.pageErrors?.map(hidden) } };
    } finally { clearInterval(holding); }
  } catch (error) { say(hidden(error.stack ?? error)); return { ok: false, over: hidden(error.message ?? error).split('\n')[0] }; }
  finally { end?.(); await film?.catch(() => {}); closeViewers(); }
}

async function main(argv) {
  const { values: o } = parseArgs({ args: argv, options: {
    out: { type: 'string' }, plan: { type: 'string', default: 'mars:deck_single' }, camera: { type: 'string', multiple: true, default: CAMERA },
    hour: { type: 'string', default: '15:00' }, weather: { type: 'string', default: 'clear' }, size: { type: 'string', default: '1920x1080' },
    fps: { type: 'string', default: '60' }, mbps: { type: 'string', default: '40' }, stills: { type: 'string' }, cameras: { type: 'string', multiple: true, default: [] },
    world: { type: 'string' }, still: { type: 'string', default: '180' },
  } });
  if (o.world ? !o.out || o.stills : !o.out && !o.stills) throw Error('film.mjs [--world <page>] --out <file.mp4> | --stills <folder>');
  process.env.LV_CHROME_ARGS ??= launchArgs().args.join(' ');
  const [width, height] = o.size.split('x').map(Number);
  const take = (page, out, camera, more) => {
    const url = new URL(page);
    if (o.weather !== 'world') url.searchParams.set('weather', o.weather);
    return capture({ url: url.href, remote: !!o.world, out: resolve(out), size: o.size, hour: more.hour ?? o.hour, fps: Number(o.fps), mbps: Number(o.mbps), preset: 'veryfast', log: console.error,
      shot: cameraShot(moveOf([camera].flat()), more.seconds, width / height), ...more });
  };
  const t0 = Date.now(), say = (...words) => console.error(((Date.now() - t0) / 1000).toFixed(1), ...words);
  const onError = error => say('failed', error.step ?? '', error.detail ?? '', error.stack ?? error);
  if (o.world) {
    await mkdir(dirname(resolve(o.out)), { recursive: true });
    const result = await filmWorld({ world: o.world, plan: o.plan, cameras: o.camera, take, out: o.out, stillMs: Number(o.still) * 1000, say });
    console.log(JSON.stringify(result, null, 1));
    return result.ok ? 0 : 1;
  }
  if (o.stills) {
    await mkdir(o.stills, { recursive: true });
    await rehearseLocal({ plan: o.plan, onError, onReady: async ({ page }) => {
      // a camera may carry its own hour: x,y,z/x,y,z/fov@HH:MM
      for (const [i, camera] of (o.cameras.length ? o.cameras : o.camera).entries()) {
        const [pose, hour] = camera.split('@');
        await take(page, join(o.stills, `camera-${i + 1}.mp4`), pose, { seconds: 2, settle: 4, ...(/^\d\d:\d\d$/.test(hour) ? { hour } : {}) });
        say(`camera ${i + 1}: ${camera}`);
      }
      throw Error('stills taken; the build is not opened');
    } });
    return 0;
  }
  await mkdir(dirname(resolve(o.out)), { recursive: true });
  let end, film, from;
  const until = new Promise(done => { end = done; });
  const result = await rehearseLocal({ plan: o.plan, onError,
    async onReady({ page }) {
      await new Promise((play, stop) => {
        film = take(page, o.out, o.camera, { seconds: MOST_S, until, onPlay: () => { from = Date.now(); play(); } });
        film.catch(stop);
      });
      await sleep(LEAD_MS);
      say(`the build opens ${((Date.now() - from) / 1000).toFixed(1)} s into the film`);
    },
    async onBuilt() { say(`all parts are in ${((Date.now() - from) / 1000).toFixed(1)} s into the film`); await sleep(STAND_MS); },
    async onLeft() { say(`the last leave is answered ${((Date.now() - from) / 1000).toFixed(1)} s into the film`); await sleep(LEAD_MS); end(); await film; },
  });
  end();
  const clip = await film?.catch(error => ({ failed: String(error.message ?? error) }));
  console.log(JSON.stringify({ ...result, film: clip && (clip.failed ? clip : { frames: clip.pacing?.frames, fps: clip.pacing?.fps, ms: clip.pacing?.ms, over25ms: clip.pacing?.over25ms, slowBySecond: clip.pacing?.slowBySecond, gpu: clip.gpu, streams: clip.streams, pageErrors: clip.pageErrors }) }, null, 1));
  return result.ok && clip && !clip.failed ? 0 : 1;
}

if (isMain(import.meta.url)) main(process.argv.slice(2)).then(code => { process.exitCode = code; }, error => { console.error(error); process.exitCode = 1; });
