#!/usr/bin/env node
// camera-reel/films/sheets.mjs: a film as pictures, for a reader who cannot play one (#10944).
//
//   node tools/film/camera-reel/films/sheets.mjs --film <file.mp4> --out <folder> [--cuts]
//
// minute-<n>.png  one picture every 2 s, 30 to a minute, read left to right, the film's time on each
// cuts-<n>.png    with --cuts: the last picture before and the first after every cut of the film's own list (film.mjs
//                 writes it beside the film). For whoever works on a director, never for a blind reader: how often a film
//                 cuts tells the two apart before it is looked at.
//
// Pictures cannot show timing: what stands still for less than 2 s is not seen.
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { isMain } from '../../../lib/is-main.mjs';
import { labelGraph, renderLabels, stillInput } from '../labels.mjs';
import { sheetArgs } from '../reel.mjs';

export const EVERY_S = 2, CUTS_A_SHEET = 12;

const run = (cmd, args) => { const p = spawnSync(cmd, args, { encoding: 'utf8', maxBuffer: 1 << 28, timeout: 600_000, killSignal: 'SIGKILL' }); if (p.status !== 0) throw Error(`${cmd}: ${(p.stderr || String(p.error)).slice(-400)}`); return p; };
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
/** The pictures of a cut sheet by number, two a cut: the last one before the cut and the first after it. Cuts that lie
 *  close share pictures, and each still has its own two. */
export const cutPictures = (cuts, fps, seconds) => cuts.map((t) => Math.round(t * fps)).filter((n) => n > 0 && n < Math.round(seconds * fps)).flatMap((n) => [n - 1, n]);

export async function sheets({ film, out, cuts = false }) {
  film = resolve(film); out = resolve(out);
  const list = `${film}.list.json`, { seconds, fps } = probe(film), minutes = minutesOf(seconds), work = join(out, '.work'), files = [];
  if (cuts && !existsSync(list)) throw Error('--cuts: the film has no list of its shots beside it');
  mkdirSync(work, { recursive: true });
  try {
    const { glyphs } = await renderLabels([], work);
    minutes.forEach((m, i) => { files.push(`minute-${i + 1}.png`); run('ffmpeg', sheetArgs(film, join(out, files.at(-1)), { fps: 1 / EVERY_S, from: m.from, to: m.to, cols: 5, cellW: 384, frames: m.pictures, glyphs })); });
    const all = cuts ? cutPictures(JSON.parse(readFileSync(list, 'utf8')).cuts, fps, seconds) : [];
    for (let i = 0, page = 1; i < all.length; i += 2 * CUTS_A_SHEET, page++) {
      const some = all.slice(i, i + 2 * CUTS_A_SHEET), once = [...new Set(some)].sort((a, b) => a - b), name = (kind, n) => join(work, `${kind}${page}-${String(n).padStart(3, '0')}.png`);
      run('ffmpeg', ['-y', '-loglevel', 'error', '-i', film, ...stillInput(glyphs), '-filter_complex', [`[0:v]select='${once.map((n) => `eq(n,${n})`).join('+')}'[p]`, ...labelGraph('[p]', { glyphs: 1, out: 'l' }), '[l]scale=480:-2[v]'].join(';'), '-map', '[v]', '-fps_mode', 'passthrough', '-frames:v', String(once.length), join(work, `once${page}-%03d.png`)]);
      some.forEach((n, k) => copyFileSync(name('once', once.indexOf(n) + 1), name('cell', k + 1)));
      files.push(`cuts-${page}.png`);
      run('ffmpeg', ['-y', '-loglevel', 'error', '-start_number', '1', '-i', join(work, `cell${page}-%03d.png`), '-vf', `tile=4x${Math.ceil(some.length / 4)}:padding=4:margin=4`, '-frames:v', '1', '-update', '1', join(out, files.at(-1))]);
    }
  } finally { rmSync(work, { recursive: true, force: true }); }
  return { seconds, minutes: minutes.length, files };
}

async function main() {
  const a = process.argv.slice(2), opt = (k) => { const i = a.indexOf(`--${k}`); return i >= 0 ? a[i + 1] : null; };
  if (!opt('film') || !opt('out')) { console.error('sheets.mjs --film <file.mp4> --out <folder> [--cuts]'); process.exit(2); }
  console.log(JSON.stringify(await sheets({ film: opt('film'), out: opt('out'), cuts: a.includes('--cuts') })));
}
if (isMain(import.meta.url)) main().catch((e) => { console.error(e); process.exitCode = 1; });
