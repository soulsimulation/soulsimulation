#!/usr/bin/env node
// camera-reel/films/pair.mjs: two films in blind form, in both orders (#10944).
//
//   node tools/camera-reel/films/pair.mjs --first <name>=<file.mp4> --second <name>=<file.mp4> --out <folder> [--chosen <name>]
//
// round-1/  A.mp4 and B.mp4 (which is which: a coin), their sheets in A/ and B/, and BRIEF.md for a fresh reader
// round-2/  the same two films with the letters changed over, for another fresh reader
// key.json  which film is which. A reader is given one round's folder and never this file.
// --chosen  the name of the film somebody chose earlier: the pair then tests the reader (reader.mjs test).
//
// The films must be a pair: the same length, size and rate, and where film.mjs wrote its settings beside them, the same
// recording's minutes, seed, light, weather, size and rate. What a file could tell (its name, metadata, list) is left behind.
import { randomInt } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { isMain } from '../../lib/is-main.mjs';
import { probe, sheets } from './sheets.mjs';
import { brief } from './reader.mjs';

const SAME = ['past', 'from_us', 'from', 'to', 'seed', 'lead', 'hour', 'weather', 'size', 'fps', 'gl'];
/** What makes two films no pair: `[]` when they are one. `a`, `b`: `{probe, run}`, `run` null for a film from elsewhere. */
export function unlike(a, b) {
  const out = [];
  if (Math.abs(a.probe.seconds - b.probe.seconds) > .1) out.push(`length ${a.probe.seconds} and ${b.probe.seconds} s`);
  for (const k of ['width', 'height', 'fps']) if (a.probe[k] !== b.probe[k]) out.push(`${k} ${a.probe[k]} and ${b.probe[k]}`);
  if (!a.run !== !b.run) out.push('only one has its settings beside it');
  if (a.run && b.run) for (const k of SAME) if ((a.run[k] ?? null) !== (b.run[k] ?? null)) out.push(`${k} ${a.run[k]} and ${b.run[k]}`);
  return out;
}
/** Which film has which letter in each round. */
export const rounds = (names, coin = randomInt(2)) => { const [x, y] = coin ? [names[1], names[0]] : names; return [{ A: x, B: y }, { A: y, B: x }]; };

export async function pair({ films, out, chosen = null }) {
  const names = Object.keys(films);
  if (names.length !== 2) throw Error('a pair is two films with two names');
  if (chosen !== null && !names.includes(chosen)) throw Error(`--chosen ${chosen} is neither ${names.join(' nor ')}`);
  const facts = Object.fromEntries(names.map((n) => { const f = resolve(films[n]), run = `${f}.run.json`; return [n, { file: f, probe: probe(f), run: existsSync(run) ? JSON.parse(readFileSync(run, 'utf8')) : null }]; }));
  const bad = unlike(facts[names[0]], facts[names[1]]);
  if (bad.length) throw Error(`no pair: ${bad.join('; ')}`);
  out = resolve(out);
  if (existsSync(join(out, 'key.json'))) throw Error(`${out} holds a pair already`);
  const key = rounds(names), info = {}, made = {};
  for (const [i, letters] of key.entries()) {
    const dir = join(out, `round-${i + 1}`); mkdirSync(dir, { recursive: true });
    for (const [letter, name] of Object.entries(letters)) {
      const to = join(dir, `${letter}.mp4`), p = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', facts[name].file, '-map', '0:v:0', '-c', 'copy', '-map_metadata', '-1', '-map_metadata:s:v', '-1', '-fflags', '+bitexact', '-movflags', '+faststart', to], { encoding: 'utf8' });
      if (p.status !== 0) throw Error(`ffmpeg: ${p.stderr.slice(-300)}`);
      // the sheets are of the blind copy: the two films' jumps are found the same way, from the picture alone
      if (made[name]) cpSync(made[name].dir, join(dir, letter), { recursive: true });
      else made[name] = { dir: join(dir, letter), meta: await sheets({ film: to, out: join(dir, letter) }) };
      info[letter] = made[name].meta;
    }
    writeFileSync(join(dir, 'BRIEF.md'), brief(info));
  }
  writeFileSync(join(out, 'key.json'), JSON.stringify({ schema: 'souls-film-pair/1', rounds: key, ...(chosen ? { chosen } : {}), seconds: facts[names[0]].probe.seconds }, null, 1));
  return { out, rounds: key.length, seconds: facts[names[0]].probe.seconds };
}

if (isMain(import.meta.url)) {
  const a = process.argv.slice(2), opt = (k) => { const i = a.indexOf(`--${k}`); return i >= 0 ? a[i + 1] : null; };
  const named = (v) => { const i = String(v ?? '').indexOf('='); return i > 0 ? [v.slice(0, i), v.slice(i + 1)] : null; }, first = named(opt('first')), second = named(opt('second'));
  if (!first || !second || first[0] === second[0] || !opt('out')) { console.error('pair.mjs --first <name>=<file.mp4> --second <name>=<file.mp4> --out <folder> [--chosen <name>]'); process.exit(2); }
  // which letter is which stays in key.json: whoever starts the readers need not know it
  console.log(JSON.stringify(await pair({ films: Object.fromEntries([first, second]), out: opt('out'), chosen: opt('chosen') })));
}
