#!/usr/bin/env node
// camera-reel/films/pair.mjs: two films in blind form, in both orders (#10944).
//
//   node tools/camera-reel/films/pair.mjs --first <name>=<file.mp4> --second <name>=<file.mp4> --out <folder> [--chosen <name>]
//
// round-1/  A.mp4 and B.mp4 (which is which: a coin), a sheet a minute of each in A/ and B/, and BRIEF.md
// round-2/  the same with the letters changed over, for another fresh reader
// key.json  which film is which, what each was made with, and in which seconds its director chose nothing (the picture
//           stands then, as it does on the page; nothing in the film says so)
// --chosen  the name of the film somebody chose earlier: the pair then tests the reader (reader.mjs test). Only such a
//           pair may be of films made elsewhere, of which nobody can say how they were taken.
//
// A reader never sees this folder: reader.mjs `hand` makes a copy of one round for it.
//
// The films must be a pair, or the reason why not is given: the same recording, minutes, seed, light, weather, size, rate,
// machine and browser, the same moment of the world in each picture, and both whole takes: no part of the stream late, no error in the page, no file missing, every
// picture there. The build and the query may differ: they are what a contest is about, and key.json keeps them.
// What a file could tell (its name, metadata, how often it cuts) is left behind.
import { createHash, randomInt } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { isMain } from '../../lib/is-main.mjs';
import { minutesOf, probe, sheets } from './sheets.mjs';
import { brief } from './reader.mjs';
import { TICK_US } from './film.mjs';

const SAME = { stream: (r) => r.recording?.stream, from_us: (r) => r.from_us, from: (r) => r.from, to: (r) => r.to, seed: (r) => r.seed, lead: (r) => r.lead, run_in_s: (r) => r.run_in_s, eye: (r) => r.eye, at: (r) => r.at, hour: (r) => r.hour, weather: (r) => r.weather, size: (r) => r.size, fps: (r) => r.fps, gl: (r) => r.gl, browser: (r) => r.browser };
/** So many of a film's pictures must be moments of their own (the first films made: 99.5 % and more). */
const MOMENTS = 0.98;
/** So many of its steps from picture to picture may be uneven: seen as jerks, not as the camera (the first ones made: none, or one in 2,700). */
const UNEVEN = 0.002;
/** So far apart may the world's moments be in the same picture of both films, ms: the page's own arithmetic is up to 0.005 apart. */
const APART_MS = 1;
/** And a Soul's place in them, m. */
const SOUL_M = 0.1;

/** The most two films' moments are apart, picture by picture, ms (`<film>.track.json`), or null when that cannot be told. */
export function apart(a, b) {
  if (!a?.length || a.length !== b?.length) return null;
  let most = 0;
  for (const [i, t] of a.entries()) { if (!Number.isFinite(t) || !Number.isFinite(b[i])) return null; most = Math.max(most, Math.abs(t - b[i]) * TICK_US / 1000); }
  return most;
}

/** What is wrong with a take by its settings (`<film>.run.json`), `[]` when it is whole. */
export function flaws(run) {
  const out = [], p = run.pictures ?? {}, want = Math.round((run.to - run.from) * run.fps);
  if (run.schema !== 'souls-film/1') return ['its settings are not film.mjs\'s'];
  for (const k of ['recording', 'build']) if (!run[k]) out.push(`its settings name no ${k}`);
  if (run.past) out.push('it was filmed in the page\'s replay (--past)');
  if (run.parts_late !== 0) out.push(`${run.parts_late ?? 'unknown'} parts of the stream came late`);
  if (run.errors?.length !== 0) out.push(`the page had errors: ${run.errors?.[0] ?? 'unknown'}`);
  if (run.missing?.length !== 0) out.push(`files were missing: ${run.missing?.slice(0, 3).join(', ') ?? 'unknown'}`);
  if (p.file !== want) out.push(`${p.file} pictures for ${want}`);
  if (!(p.moments >= MOMENTS * want)) out.push(`only ${p.moments} of ${want} pictures are a moment of their own`);
  if (!(p.uneven <= UNEVEN * want)) out.push(`the world goes on unevenly ${p.uneven ?? 'an unknown number of'} times (${p.step_ms?.join(' to ') ?? '?'} ms from picture to picture)`);
  if (p.black !== 0) out.push(`${p.black ?? 'unknown'} pictures are black`);
  return out;
}
/** Where the two pages drew a Soul in two places at the same moment (`run.souls`), said in words, `[]` when they agree. One
 *  page had left a Soul where it had been minutes before. */
export function elsewhere(a, b) {
  if (!a.souls?.length || a.souls.length !== b.souls?.length) return ['where their Souls stand is not known'];
  for (const [i, [t, was]] of a.souls.entries()) {
    const is = b.souls[i][1];
    for (const id of new Set([...Object.keys(was), ...Object.keys(is)])) {
      const name = a.names?.[id] ?? id, far = was[id] && is[id] ? Math.hypot(...was[id].map((v, k) => v - is[id][k])) : Infinity;
      if (far > SOUL_M) return [far === Infinity ? `at ${t} s only one of them shows ${name}` : `at ${t} s ${name} stands ${far.toFixed(1)} m apart in them`];
    }
  }
  return [];
}
/** What makes two films no pair: `[]` when they are one. `a`, `b`: `{name, probe, run, ticks}`, `run` null for a film from elsewhere. */
export function unlike(a, b, { known = false } = {}) {
  const out = [];
  if (Math.abs(a.probe.seconds - b.probe.seconds) > .05) out.push(`length ${a.probe.seconds} and ${b.probe.seconds} s`);
  for (const k of ['width', 'height', 'fps']) if (a.probe[k] !== b.probe[k]) out.push(`${k} ${a.probe[k]} and ${b.probe[k]}`);
  for (const f of [a, b]) if (f.run) out.push(...flaws(f.run).map((x) => `${f.name}: ${x}`)); else if (!known) out.push(`${f.name}: no settings beside it (<film>.run.json), and only a pair chosen earlier may do without`);
  if (!a.run !== !b.run) out.push('only one has its settings beside it');
  if (a.run && b.run) for (const [k, of] of Object.entries(SAME)) if ((of(a.run) ?? null) !== (of(b.run) ?? null)) out.push(`${k} ${of(a.run)} and ${of(b.run)}`);
  if (a.run && b.run) { out.push(...elsewhere(a.run, b.run)); const ms = apart(a.ticks, b.ticks); if (ms === null) out.push('the moments of their pictures are not known (<film>.track.json)'); else if (ms > APART_MS) out.push(`they show other moments of the world, up to ${ms.toFixed(0)} ms apart`); }
  return out;
}
/** Which film has which letter in each round. */
export const rounds = (names, coin = randomInt(2)) => { const [x, y] = coin ? [names[1], names[0]] : names; return [{ A: x, B: y }, { A: y, B: x }]; };

export async function pair({ films, out, chosen = null }) {
  const names = Object.keys(films);
  if (names.length !== 2) throw Error('a pair is two films with two names');
  if (chosen !== null && !names.includes(chosen)) throw Error(`--chosen ${chosen} is neither ${names.join(' nor ')}`);
  const beside = (f, what) => existsSync(`${f}.${what}.json`) ? JSON.parse(readFileSync(`${f}.${what}.json`, 'utf8')) : null;
  const facts = Object.fromEntries(names.map((n) => { const f = resolve(films[n]); return [n, { name: n, file: f, probe: probe(f), run: beside(f, 'run'), list: beside(f, 'list'), ticks: beside(f, 'track')?.map((t) => t[0]) }]; }));
  const bad = unlike(facts[names[0]], facts[names[1]], { known: chosen !== null });
  if (bad.length) throw Error(`no pair: ${bad.join('; ')}`);
  out = resolve(out);
  if (existsSync(join(out, 'key.json'))) throw Error(`${out} holds a pair already`);
  const key = rounds(names), made = {}, seconds = facts[names[0]].probe.seconds;
  for (const [i, letters] of key.entries()) {
    const dir = join(out, `round-${i + 1}`); mkdirSync(dir, { recursive: true });
    for (const [letter, name] of Object.entries(letters)) {
      const to = join(dir, `${letter}.mp4`), p = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', facts[name].file, '-map', '0:v:0', '-c', 'copy', '-map_metadata', '-1', '-map_metadata:s:v', '-1', '-fflags', '+bitexact', '-movflags', '+faststart', to], { encoding: 'utf8', timeout: 600_000 });
      if (p.status !== 0) throw Error(`ffmpeg: ${(p.stderr || String(p.error)).slice(-300)}`);
      if (made[name]) cpSync(made[name], join(dir, letter), { recursive: true });
      else await sheets({ film: to, out: join(dir, letter) });
      made[name] ??= join(dir, letter);
    }
    writeFileSync(join(dir, 'BRIEF.md'), brief({ seconds, minutes: minutesOf(seconds).length }));
  }
  const of = (n) => ({ sha256: createHash('sha256').update(readFileSync(facts[n].file)).digest('hex'), ...(facts[n].run ? { build: facts[n].run.build, query: facts[n].run.query } : {}), ...(facts[n].list ? { nothing_chosen: facts[n].list.nothing_chosen ?? [] } : {}) });
  writeFileSync(join(out, 'key.json'), JSON.stringify({ schema: 'souls-film-pair/1', rounds: key, films: Object.fromEntries(names.map((n) => [n, of(n)])), ...(chosen !== null ? { chosen } : {}), seconds }, null, 1));
  return { out, rounds: key.length, seconds };
}

if (isMain(import.meta.url)) {
  const a = process.argv.slice(2), opt = (k) => { const i = a.indexOf(`--${k}`); return i >= 0 ? a[i + 1] : null; };
  const named = (v) => { const i = String(v ?? '').indexOf('='); return i > 0 ? [v.slice(0, i), v.slice(i + 1)] : null; }, first = named(opt('first')), second = named(opt('second'));
  if (!first || !second || first[0] === second[0] || !opt('out')) { console.error('pair.mjs --first <name>=<file.mp4> --second <name>=<file.mp4> --out <folder> [--chosen <name>]'); process.exit(2); }
  // which letter is which stays in key.json: whoever starts the readers need not know it
  console.log(JSON.stringify(await pair({ films: Object.fromEntries([first, second]), out: opt('out'), chosen: opt('chosen') })));
}
