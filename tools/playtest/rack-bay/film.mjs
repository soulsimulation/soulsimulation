#!/usr/bin/env node
// One joined build filmed for a viewer (#6499): the same rehearsal as nightly.mjs (site.mjs `rehearseLocal`: a fresh
// local world, four real Soul clients with fake minds, one `join` and one `leave` each), its page recorded uncut at real
// speed by launch-video/capture.mjs, from ten seconds before the build opens to ten seconds after the last leave.
//
//   node tools/playtest/rack-bay/film.mjs --out <file.mp4> [--plan mars:deck_single] [--camera x,y,z/x,y,z/fov[@seconds] ...]
//        [--hour HH:MM] [--weather clear|world] [--size 1920x1080] [--fps 60] [--mbps 40] [--stills <folder> --cameras <a> --cameras <b>]
//
// More than one --camera is one slow move: each is reached at its `@seconds` into the film, and the last is kept.
// --stills: no film; the staged site from each named camera, two seconds each, to choose a place from. It needs what
// arena/new-engine/old-page.mjs needs, and a graphics card for the full frame rate.
import { mkdir } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { parseArgs } from 'node:util';
import { isMain } from '../../lib/is-main.mjs';
import { capture } from '../../launch-video/capture.mjs';
import { cameraShot } from '../../launch-video/scene.mjs';
import { launchArgs } from '../lib/platform.mjs';
import { rehearseLocal } from './site.mjs';

/** From the south-west: wide while the frames are fetched and raised (the stock and the four builders' first places are
 *  in the picture), then slowly nearer for the beams, the 2x4s and the sheets. */
export const CAMERA = ['-5.9,2.8,14.9/3.4,1.4,8.4/41@0', '-5.9,2.8,14.9/3.4,1.4,8.4/41@74', '-3.4,2.5,14.2/4.3,1.5,8.2/37@94'];
const LEAD_MS = 10_000, MOST_S = 900;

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

async function main(argv) {
  const { values: o } = parseArgs({ args: argv, options: {
    out: { type: 'string' }, plan: { type: 'string', default: 'mars:deck_single' }, camera: { type: 'string', multiple: true, default: CAMERA },
    hour: { type: 'string', default: '15:00' }, weather: { type: 'string', default: 'clear' }, size: { type: 'string', default: '1920x1080' },
    fps: { type: 'string', default: '60' }, mbps: { type: 'string', default: '40' }, stills: { type: 'string' }, cameras: { type: 'string', multiple: true, default: [] },
  } });
  if (!o.out && !o.stills) throw Error('film.mjs --out <file.mp4> | --stills <folder>');
  process.env.LV_CHROME_ARGS ??= launchArgs().args.join(' ');
  const [width, height] = o.size.split('x').map(Number);
  const take = (page, out, camera, more) => {
    const url = new URL(page);
    if (o.weather !== 'world') url.searchParams.set('weather', o.weather);
    return capture({ url: url.href, out: resolve(out), size: o.size, hour: more.hour ?? o.hour, fps: Number(o.fps), mbps: Number(o.mbps), preset: 'veryfast', log: console.error,
      shot: cameraShot(moveOf([camera].flat()), more.seconds, width / height), ...more });
  };
  const t0 = Date.now(), say = (...words) => console.error(((Date.now() - t0) / 1000).toFixed(1), ...words);
  const onError = error => say('failed', error.step ?? '', error.detail ?? '', error.stack ?? error);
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
    async onLeft() { say(`the last leave is answered ${((Date.now() - from) / 1000).toFixed(1)} s into the film`); await sleep(LEAD_MS); end(); await film; },
  });
  end();
  const clip = await film?.catch(error => ({ failed: String(error.message ?? error) }));
  console.log(JSON.stringify({ ...result, film: clip && (clip.failed ? clip : { frames: clip.pacing?.frames, fps: clip.pacing?.fps, ms: clip.pacing?.ms, over25ms: clip.pacing?.over25ms, slowBySecond: clip.pacing?.slowBySecond, gpu: clip.gpu, streams: clip.streams, pageErrors: clip.pageErrors }) }, null, 1));
  return result.ok && clip && !clip.failed ? 0 : 1;
}

if (isMain(import.meta.url)) main(process.argv.slice(2)).then(code => { process.exitCode = code; }, error => { console.error(error); process.exitCode = 1; });
