#!/usr/bin/env node
// camera-reel/films/sheets.mjs: a film as pictures, for a reader who cannot play one (#10944).
//
//   node tools/camera-reel/films/sheets.mjs --film <file.mp4> --out <folder>
//
// minute-<n>.png  one picture every 2 s, 30 to a minute, read left to right, the film's time on each
// cuts-<n>.png    the picture just before and the one just after every jump of the picture, side by side, with their times
// sheets.json     the times of all of them. A jump is a cut or a jerk of the camera, found in the picture (and where the
//                 film's own list, if it lies beside it as film.mjs writes it, says a cut is). Pictures cannot show timing:
//                 what stands still for less than 2 s is not seen.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';
import { labelGraph, renderLabels, stillInput } from '../labels.mjs';
import { sheetArgs } from '../reel.mjs';

export const EVERY_S = 2, CUTS_A_SHEET = 12;
/** How much of the picture changes at once in a jump (ffmpeg's scene score, 0 to 1; the cuts of the first films made: 0.37 and more). */
const JUMP = 0.25;

const run = (cmd, args) => { const p = spawnSync(cmd, args, { encoding: 'utf8', maxBuffer: 1 << 28 }); if (p.status !== 0) throw Error(`${cmd}: ${(p.stderr || String(p.error)).slice(-400)}`); return p; };
/** `{seconds, fps, width, height, tags}` of a film. */
export function probe(film) {
  const j = JSON.parse(run('ffprobe', ['-v', 'error', '-select_streams', 'v:0', '-show_entries', 'stream=width,height,avg_frame_rate,duration:format=duration:format_tags', '-of', 'json', film]).stdout), s = j.streams[0], [n, d] = s.avg_frame_rate.split('/').map(Number);
  return { seconds: Number(s.duration ?? j.format.duration), fps: n / d, width: s.width, height: s.height, tags: j.format.tags ?? {} };
}
/** The minutes of a film: `[{from, to, pictures}]`. A last bit shorter than one picture's step is left to the minute before it. */
export function minutesOf(seconds) {
  const out = [];
  for (let from = 0; from < seconds - (from ? EVERY_S : 0); from += 60) { const to = Math.min(seconds, from + 60); out.push({ from, to, pictures: Math.max(1, Math.ceil((to - from) / EVERY_S)) }); }
  return out;
}
/** Two lists of cuts as one: what lies within a quarter second is one cut, at the time the picture gives (`seen`). */
export const mergeCuts = (seen, told, seconds) => [...seen, ...told.filter((t) => !seen.some((s) => Math.abs(s - t) < .25))].filter((t) => t > .1 && t < seconds - .1).sort((a, b) => a - b);

export async function sheets({ film, out }) {
  film = resolve(film); out = resolve(out); mkdirSync(out, { recursive: true });
  const { seconds, fps } = probe(film), work = join(out, '.labels'); mkdirSync(work, { recursive: true });
  const { glyphs } = await renderLabels([], work), minutes = minutesOf(seconds);
  minutes.forEach((m, i) => run('ffmpeg', sheetArgs(film, join(out, `minute-${i + 1}.png`), { fps: 1 / EVERY_S, from: m.from, to: m.to, cols: 5, cellW: 384, frames: m.pictures, glyphs })));
  const seen = [...run('ffmpeg', ['-hide_banner', '-i', film, '-vf', `select='gt(scene,${JUMP})',metadata=print`, '-an', '-f', 'null', '-']).stderr.matchAll(/pts_time:([\d.]+)/g)].map((m) => Number(m[1]));
  const list = `${film}.list.json`, cuts = mergeCuts(seen, existsSync(list) ? JSON.parse(readFileSync(list, 'utf8')).cuts : [], seconds), files = [];
  for (let i = 0; i < cuts.length; i += CUTS_A_SHEET) {
    const some = cuts.slice(i, i + CUTS_A_SHEET), file = `cuts-${files.length + 1}.png`;
    const pick = some.flatMap((t) => { const n = Math.round(t * fps); return [n - 2, n + 1]; }).map((n) => `eq(n,${n})`).join('+');
    run('ffmpeg', ['-y', '-loglevel', 'error', '-i', film, ...stillInput(glyphs), '-filter_complex', [`[0:v]select='${pick}'[p]`, ...labelGraph('[p]', { glyphs: 1, out: 'l' }), `[l]scale=480:-2,tile=4x${Math.ceil(some.length / 2)}:padding=4:margin=4[v]`].join(';'), '-map', '[v]', '-frames:v', '1', '-update', '1', join(out, file)]);
    files.push(file);
  }
  rmSync(work, { recursive: true, force: true });
  const meta = { seconds: +seconds.toFixed(2), every_s: EVERY_S, minutes: minutes.map((m, i) => ({ file: `minute-${i + 1}.png`, from: m.from, to: +m.to.toFixed(2) })), cuts: cuts.map((t) => +t.toFixed(2)), cut_files: files };
  writeFileSync(join(out, 'sheets.json'), JSON.stringify(meta, null, 1));
  return meta;
}

if (isMain(import.meta.url)) {
  const a = process.argv.slice(2), opt = (k) => { const i = a.indexOf(`--${k}`); return i >= 0 ? a[i + 1] : null; };
  if (!opt('film') || !opt('out')) { console.error('sheets.mjs --film <file.mp4> --out <folder>'); process.exit(2); }
  console.log(JSON.stringify(await sheets({ film: opt('film'), out: opt('out') })));
}
