#!/usr/bin/env node
// camera-reel/films/pair.mjs: two films in blind form, in both orders (#10944).
//
//   node tools/camera-reel/films/pair.mjs --first <name>=<file.mp4> --second <name>=<file.mp4> --out <folder> [--chosen <name> | --proof]
//
// round-1/  A.mp4 and B.mp4 (which is which: a coin), a sheet a minute of each in A/ and B/, and BRIEF.md
// round-2/  the same with the letters changed over, for another fresh reader
// key.json  which film is which, each one's settings whole (its run.json: recording, seed, span, build, query, director),
//           and in which seconds its director chose nothing (the picture stands then, as it does on the page; nothing in the
//           film says so)
// --chosen  the name of the film somebody chose earlier: the pair then tests the reader (reader.mjs test). Only such a
//           pair may be of films made elsewhere, of which nobody can say how they were taken.
// --proof   a pair of two identical sides, to prove the tool: key.json says so, and reader.mjs `hand` gives none out.
//
// A reader never sees this folder: reader.mjs `hand` makes a copy of one round for it.
//
// The films must be a pair, or the reason why not is given: everything but the director is the same (recording, minutes,
// seed, light, weather, size, rate, machine, browser, the page's build and what else its address asked), each page ran the
// director it was asked for, each picture is the same moment of the world, and both are whole takes: no part of the stream
// late, no error in the page, no file missing, every picture there. And the two sides must differ.
// What a file could tell (its name, metadata, size, how often it cuts) is left behind.
import { randomInt } from 'node:crypto';
import { appendFileSync, cpSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { isMain } from '../../lib/is-main.mjs';
import { minutesOf, probe, sheets } from './sheets.mjs';
import { brief } from './reader.mjs';
import { askedOf, sumOf, TICK_US } from './film.mjs';

const SAME = { stream: (r) => r.recording?.stream, from_us: (r) => r.from_us, from: (r) => r.from, to: (r) => r.to, seed: (r) => r.seed, lead: (r) => r.lead, run_in_s: (r) => r.run_in_s, eye: (r) => r.eye, at: (r) => r.at, hour: (r) => r.hour, weather: (r) => r.weather, size: (r) => r.size, fps: (r) => r.fps, video: (r) => r.video, gl: (r) => r.gl, browser: (r) => r.browser,
  page: (r) => r.build?.page, commit: (r) => r.build?.commit, main: (r) => r.build?.main, 'the query besides the director': (r) => JSON.stringify([...new URLSearchParams(r.query ?? '')].filter(([k]) => k !== 'director').sort()) };
/** So many of a film's pictures must be moments of their own (the first films made: 99.5 % and more). */
const MOMENTS = 0.98;
/** So many of its steps from picture to picture may be uneven: seen as jerks, not as the camera (the first ones made: none, or one in 2,700). */
const UNEVEN = 0.002;
/** In so many of its pictures the page must have looked whether something is in its camera's way, as a visitor's page does. */
const PACED = 0.95;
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

/** Why the two sides of a pair are one, or null: the same director, or the camera at the same places (within `SOUL_M`) all through. */
export function twins(a, b) {
  if (a.sha256 && a.sha256 === b.sha256) return 'they are one film';
  const who = (f) => f.run?.director ?? askedOf(f.run?.query);
  if (who(a) && who(a) === who(b)) return `both are ${who(a)}'s`;
  const [s, t] = [a.track, b.track], near = (p, q) => p?.length === 7 && q?.length === 7 && Math.hypot(p[1] - q[1], p[2] - q[2], p[3] - q[3]) <= SOUL_M && Math.hypot(p[4] - q[4], p[5] - q[5], p[6] - q[6]) <= SOUL_M;
  return s?.length && s.length === t?.length && s.every((p, i) => near(p, t[i])) ? 'they show the same from the same places all through' : null;
}
/** Files made as long as the longest of them, by a box at the end that players pass over (ISO 14496-12, `free`). */
export function sameSize(files) {
  const size = Math.max(...files.map((f) => statSync(f).size)) + 8;
  for (const f of files) { const box = Buffer.alloc(size - statSync(f).size); box.writeUInt32BE(box.length); box.write('free', 4); appendFileSync(f, box); }
}

/** When a still world wakes, the page has its first motion late, and its picture of the world may stand for about a tenth
 *  of a second. That is the page's own, as every visitor has it, and no fault of a take, if it is no longer than this,
 *  ms, no more often in a film, and comes so soon after a stretch without a part, µs. In none of the films may the camera stop with it, going under `camera` of
 *  its pace (`cameraIn`). */
export const STANDS = { ms: 150, times: 3, after_us: 1_000_000, camera: 0.25 };
/** Where the world stands or nearly stands in a film: `[{from, to, ms, at_us}]`, its pictures `from` to `to` that brought too
 *  little of it or none, how long they last, and the world's time there. Null when an uneven step is not of that kind, or the moments are not known. */
export function standsIn({ ticks, run }) {
  if (!ticks?.length || !ticks.every(Number.isFinite)) return null;
  const even = 1000 / run.fps, out = []; let count = 0;
  for (let i = 1; i < ticks.length; i++) {
    const ms = (ticks[i] - ticks[i - 1]) * TICK_US / 1000;
    if (ms > .75 * even && ms < 1.25 * even) continue;
    if (ms < -.01 || ms > even) return null;
    count++;
    const last = out.at(-1); if (last?.to === i - 1) { last.to = i; last.ms += even; } else out.push({ from: i, to: i, ms: even, at_us: ticks[i] * TICK_US });
  }
  return count === run.pictures?.uneven ? out : null;
}
/** What a film's camera does in a stand: 'cuts', 'stops' with the world, 'moves' or 'rests'. A camera tied to the world's time
 *  goes on by as much as the world does, some of a step in the stand's first picture and then nothing. So what counts is how
 *  far it goes beyond that, in what is missing of the world's steps: 'stops' if that is under a quarter of its pace in the
 *  quarter second before and also after, up to a cut (one that slows down by itself is slower after it too). The track is in
 *  whole centimetres: where it would not have gone two of them, nobody sees a stop. */
export function cameraIn({ track, list, run }, { from, to }) {
  const cuts = new Set((list?.cuts ?? []).map((t) => Math.round(t * run.fps))), even = 1000 / run.fps;
  for (let i = from; i <= to; i++) if (cuts.has(i)) return 'cuts';
  const goes = (i) => Math.hypot(...[1, 2, 3].map((k) => track[i][k] - track[i - 1][k])) + Math.hypot(...[4, 5, 6].map((k) => track[i][k] - track[i - 1][k]));
  const pace = (at, by) => { let sum = 0, n = 0; for (let i = at; n < Math.round(run.fps / 4) && i > 0 && i < track.length && !cuts.has(i); i += by) { sum += goes(i); n++; } return n ? sum / n : null; };
  let went = 0, world = 0; for (let i = from; i <= to; i++) { went += goes(i); world += (track[i][0] - track[i - 1][0]) * TICK_US / 1000 / even; }
  const missing = to - from + 1 - world, sides = [pace(from - 1, -1), pace(to + 1, 1)].filter((p) => p !== null);
  if (sides.length && sides.every((p) => p * missing >= .02 && went - p * world < STANDS.camera * p * missing)) return 'stops';
  return went ? 'moves' : 'rests';
}
/** Whether the stands in a span's films are the page's own: `{stands}`, or `{not: [reasons]}`. `films`: all of the span; `still`: the
 *  recording's stretches without a part (stream.mjs `stillIn`). */
export function pagesOwn(films, still) {
  const all = films.map(standsIn), not = [], [first] = all, s = (i) => `${(i / films[0].run.fps).toFixed(2)} s`;
  for (const [k, l] of all.entries()) if (!l) not.push(`${films[k].name}: a step that is no stand of the world`);
  if (not.length) return { not };
  for (const [k, l] of all.entries()) if (JSON.stringify(l.map((x) => [x.from, x.to])) !== JSON.stringify(first.map((x) => [x.from, x.to]))) not.push(`the world stands at other pictures in ${films[0].name} and ${films[k].name}`);
  if (first.length > STANDS.times) not.push(`the world stands ${first.length} times, ${STANDS.times} at most`);
  for (const x of first) {
    if (x.ms > STANDS.ms) not.push(`the world stands for ${x.ms.toFixed(0)} ms at ${s(x.from)}, ${STANDS.ms} at most`);
    // (the page's own arithmetic is some millionths of a second beside a part's end)
    x.still_us = still.find(([, to]) => x.at_us >= to - 1000 && x.at_us - to <= STANDS.after_us) ?? null;
    if (!x.still_us) not.push(`the world stands at ${s(x.from)}, and no stretch without a part ends within the second before`);
    x.camera = Object.fromEntries(films.map((f) => [f.name, cameraIn(f, x)]));
    const does = Object.values(x.camera);
    if (does.includes('stops')) not.push(`the camera stops with the world at ${s(x.from)}: ${Object.keys(x.camera).filter((n) => x.camera[n] === 'stops').join(', ')}`);
    if (does.includes('cuts') && !does.every((v) => v === 'cuts')) not.push(`the world stands at ${s(x.from)}, with a cut in one film and none in another`);
  }
  return not.length ? { not } : { stands: first.map((x) => ({ at_s: +(x.from / films[0].run.fps).toFixed(2), pictures: [x.from, x.to], ms: +x.ms.toFixed(1), still_us: x.still_us, camera: x.camera })) };
}

/** What is wrong with a take by its settings (`<film>.run.json`), `[]` when it is whole. `stands`: that the world stands in it is the page's own (`pagesOwn`). */
export function flaws(run, { stands = false } = {}) {
  const out = [], p = run.pictures ?? {}, want = Math.round((run.to - run.from) * run.fps);
  if (run.schema !== 'souls-film/1') return ['its settings are not film.mjs\'s'];
  for (const k of ['recording', 'build']) if (!run[k]) out.push(`its settings name no ${k}`);
  for (const k of ['commit', 'main']) if (run.build && !run.build[k]) out.push(k === 'main' ? 'its page\'s build names no commit of main' : 'which commit its page was built from is not known');
  if (!run.director || run.director !== (askedOf(run.query) ?? run.director)) out.push(`its page ran ${run.director ?? 'a director it did not name'}, and was asked for ${askedOf(run.query) ?? 'its own'}`);
  if (!run.hour) out.push('its light is not set (--hour)');
  if (run.past) out.push('it was filmed in the page\'s replay (--past)');
  if (run.parts_late !== 0) out.push(`${run.parts_late ?? 'unknown'} parts of the stream came late`);
  if (run.errors?.length !== 0) out.push(`the page had errors: ${run.errors?.[0] ?? 'unknown'}`);
  if (run.missing?.length !== 0) out.push(`files were missing: ${run.missing?.slice(0, 3).join(', ') ?? 'unknown'}`);
  if (p.file !== want) out.push(`${p.file} pictures for ${want}`);
  if (!(p.moments >= MOMENTS * want)) out.push(`only ${p.moments} of ${want} pictures are a moment of their own`);
  if (!stands && !(p.uneven <= UNEVEN * want)) out.push(`the world goes on unevenly ${p.uneven ?? 'an unknown number of'} times (${p.step_ms?.join(' to ') ?? '?'} ms from picture to picture)`);
  if (!(run.paced >= PACED)) out.push(`its page looked for what is in the camera's way in ${Number.isFinite(run.paced) ? `${+(run.paced * 100).toFixed(1)} %` : 'an unknown share'} of the pictures only`);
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
/** In which settings two takes differ besides the director, `[]` when in none. `but`: those that may. */
export const differ = (a, b, but = []) => Object.entries(SAME).filter(([k, of]) => !but.includes(k) && (of(a) ?? null) !== (of(b) ?? null)).map(([k, of]) => `${k} ${of(a)} and ${of(b)}`);
/** What makes two films no pair: `[]` when they are one. `a`, `b`: `{name, probe, run, ticks}`, `run` null for a film from elsewhere.
 *  `stands`: as in `flaws`. `other`: `{director, commit}`, the one director whose page may be another build's, of that commit (set.mjs `declared`). */
export function unlike(a, b, { known = false, other = null, stands = false } = {}) {
  const out = [], theirs = other ? [a, b].filter((f) => f.run?.director === other.director) : [], may = theirs.length === 1 && theirs[0].run.build?.commit === other.commit ? ['page', 'commit'] : [];
  if (Math.abs(a.probe.seconds - b.probe.seconds) > .05) out.push(`length ${a.probe.seconds} and ${b.probe.seconds} s`);
  for (const k of ['width', 'height', 'fps']) if (a.probe[k] !== b.probe[k]) out.push(`${k} ${a.probe[k]} and ${b.probe[k]}`);
  for (const f of [a, b]) if (f.run) out.push(...flaws(f.run, { stands }).map((x) => `${f.name}: ${x}`)); else if (!known) out.push(`${f.name}: no settings beside it (<film>.run.json), and only a pair chosen earlier may do without`);
  if (!a.run !== !b.run) out.push('only one has its settings beside it');
  if (a.run && b.run) out.push(...differ(a.run, b.run, may));
  if (a.run && b.run) { out.push(...elsewhere(a.run, b.run)); const ms = apart(a.ticks, b.ticks); if (ms === null) out.push('the moments of their pictures are not known (<film>.track.json)'); else if (ms > APART_MS) out.push(`they show other moments of the world, up to ${ms.toFixed(0)} ms apart`); }
  return out;
}
/** Which film has which letter in each round. */
export const rounds = (names, coin = randomInt(2)) => { const [x, y] = coin ? [names[1], names[0]] : names; return [{ A: x, B: y }, { A: y, B: x }]; };

/** A film and what film.mjs left beside it, or the reason why the two do not belong together. */
export function factsOf(name, file) {
  const f = resolve(file), sha256 = sumOf(f), beside = (what) => (existsSync(`${f}.${what}.json`) ? JSON.parse(readFileSync(`${f}.${what}.json`, 'utf8')) : null), track = beside('track'), run = beside('run');
  if (run) for (const [what, was, is] of [['film', run.sha256, sha256], ...['list', 'track'].map((k) => [k, run.beside?.[k], existsSync(`${f}.${k}.json`) ? sumOf(`${f}.${k}.json`) : null])]) {
    if (!was) throw Error(`${file}: its settings name no sum of its ${what}: film it again`);
    if (was !== is) throw Error(`${file}: its settings (<film>.run.json) are of another ${what}`);
  }
  return { name, file: f, sha256, track, probe: probe(f), run, list: beside('list'), ticks: track?.map((t) => t[0]) };
}
/** A film's picture alone, as it was encoded, with nothing in the file that says what it is. */
export function bare(film, to) {
  const p = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', film, '-map', '0:v:0', '-c', 'copy', '-map_metadata', '-1', '-map_metadata:s:v', '-1', '-fflags', '+bitexact', '-movflags', '+faststart', to], { encoding: 'utf8', timeout: 600_000 });
  if (p.status !== 0) throw Error(`ffmpeg: ${(p.stderr || String(p.error)).slice(-300)}`);
}
/** What a key keeps of a film. */
export const kept = (f) => ({ sha256: f.sha256, ...(f.run ? { run: f.run } : {}), ...(f.list ? { nothing_chosen: f.list.nothing_chosen ?? [] } : {}) });

export async function pair({ films, out, chosen = null, proof = false }) {
  const names = Object.keys(films);
  if (names.length !== 2) throw Error('a pair is two films with two names');
  if (chosen !== null && !names.includes(chosen)) throw Error(`--chosen ${chosen} is neither ${names.join(' nor ')}`);
  if (proof && chosen !== null) throw Error('a proof pair tests no reader: --proof or --chosen');
  const facts = Object.fromEntries(names.map((n) => [n, factsOf(n, films[n])]));
  const bad = unlike(facts[names[0]], facts[names[1]], { known: chosen !== null });
  if (bad.length) throw Error(`no pair: ${bad.join('; ')}`);
  const one = twins(facts[names[0]], facts[names[1]]);
  if (one && !proof) throw Error(`no pair: ${one} (--proof makes a pair that proves the tool and is given to no reader)`);
  if (proof && !one) throw Error('no proof: the two sides differ');
  out = resolve(out);
  if (existsSync(join(out, 'key.json'))) throw Error(`${out} holds a pair already`);
  const key = rounds(names), made = {}, seconds = facts[names[0]].probe.seconds;
  for (const [i, letters] of key.entries()) {
    const dir = join(out, `round-${i + 1}`); mkdirSync(dir, { recursive: true });
    for (const [letter, name] of Object.entries(letters)) {
      const to = join(dir, `${letter}.mp4`); bare(facts[name].file, to);
      if (made[name]) cpSync(made[name], join(dir, letter), { recursive: true });
      else await sheets({ film: to, out: join(dir, letter) });
      made[name] ??= join(dir, letter);
    }
    sameSize(['A', 'B'].map((l) => join(dir, `${l}.mp4`)));
    writeFileSync(join(dir, 'BRIEF.md'), brief({ seconds, minutes: minutesOf(seconds).length }));
  }
  writeFileSync(join(out, 'key.json'), JSON.stringify({ schema: 'souls-film-pair/1', rounds: key, films: Object.fromEntries(names.map((n) => [n, kept(facts[n])])), ...(chosen !== null ? { chosen } : {}), ...(proof ? { proof } : {}), seconds }, null, 1));
  return { out, rounds: key.length, seconds, ...(proof ? { proof } : {}) };
}

async function main() {
  const a = process.argv.slice(2), opt = (k) => { const i = a.indexOf(`--${k}`); return i >= 0 ? a[i + 1] : null; };
  const named = (v) => { const i = String(v ?? '').indexOf('='); return i > 0 ? [v.slice(0, i), v.slice(i + 1)] : null; }, first = named(opt('first')), second = named(opt('second'));
  if (!first || !second || first[0] === second[0] || !opt('out')) { console.error('pair.mjs --first <name>=<file.mp4> --second <name>=<file.mp4> --out <folder> [--chosen <name> | --proof]'); process.exit(2); }
  // which letter is which stays in key.json: whoever starts the readers need not know it
  console.log(JSON.stringify(await pair({ films: Object.fromEntries([first, second]), out: opt('out'), chosen: opt('chosen'), proof: a.includes('--proof') })));
}
if (isMain(import.meta.url)) main().catch((e) => { console.error(e); process.exitCode = 1; });
