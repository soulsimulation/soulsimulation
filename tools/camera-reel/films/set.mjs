#!/usr/bin/env node
// camera-reel/films/set.mjs: several directors over several spans, for a person to choose among without knowing which is which (#10944).
//
//   node tools/camera-reel/films/set.mjs --span <a.mp4,b.mp4,c.mp4> --span ... [--reserve <a.mp4,b.mp4,c.mp4> ...]
//        --out <folder> --key <file outside it>
//
// <out>/span-1/  A.mp4, B.mp4, C.mp4: that span by each director, which is which by a lot of its own for every span. Nothing
//                else is in the folder: it is what the person gets, whole. Every file in it has the same size and time.
// <key>          which letter is whose, each film's settings whole, and which spans were passed over and why. The person
//                gets it after choosing.
//
// The films are film.mjs's, with their settings beside them: whose a film is stands there, not on the command line. The same
// directors in every span, seed 1, and each two films of a span are a pair by every rule of pair.mjs. Between spans only the
// recording and the seconds differ. A span in which two directors made the same film is passed over for the next reserve.
// Anything else that is wrong ends it, with the reason, and nothing is written.
import { randomInt } from 'node:crypto';
import { existsSync, mkdirSync, renameSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';
import { bare, differ, factsOf, kept, sameSize, twins, unlike } from './pair.mjs';

const SEED = 1, LETTERS = 'ABCDEFGH';
const pairsOf = (l) => l.flatMap((a, i) => l.slice(i + 1).map((b) => [a, b]));
const where = ({ run }) => ({ recording: run.recording.name, from: run.from, to: run.to });
const said = (f) => { const w = where(f); return `${w.recording} ${w.from} to ${w.to} s`; };

/** The names in an order drawn by lot, every order as likely. */
export function lot(names, draw = randomInt) {
  const l = [...names];
  for (let i = l.length - 1; i > 0; i--) { const j = draw(i + 1); [l[i], l[j]] = [l[j], l[i]]; }
  return l;
}

/** Which spans are shown: `{spans, passed_over}`, or the reason why there is no set. `spans`, `reserves`: lists of a span's films (pair.mjs `factsOf`). */
export function arrange(spans, reserves = []) {
  const names = (films) => films.map((f) => f.name).sort().join(', '), bad = [], all = [...spans, ...reserves];
  if (!spans.length || spans[0].length < 2 || spans[0].length > LETTERS.length) throw Error('a set is one span or more, of two directors or more');
  for (const films of all) for (const f of films) if (!f.run) throw Error(`${basename(f.file)}: no settings beside it (<film>.run.json)`);
  for (const films of all) {
    const at = said(films[0]);
    if (new Set(films.map((f) => f.name)).size < films.length) bad.push(`${at}: a director is there twice (${names(films)})`);
    if (names(films) !== names(spans[0])) bad.push(`${at}: ${names(films)}, and in the first span ${names(spans[0])}`);
    for (const f of films) if (f.run.seed !== SEED) bad.push(`${at}: ${f.name} has seed ${f.run.seed}, not ${SEED}`);
    for (const [a, b] of pairsOf(films)) bad.push(...unlike(a, b).map((x) => `${at}, ${a.name} and ${b.name}: ${x}`));
    bad.push(...differ(spans[0][0].run, films[0].run, ['stream', 'from_us', 'from', 'to']).map((x) => `${at}: not as the first span, ${x}`));
    if (Math.abs(films[0].probe.seconds - spans[0][0].probe.seconds) > .05) bad.push(`${at}: ${films[0].probe.seconds} s, and the first span ${spans[0][0].probe.seconds}`);
  }
  if (new Set(all.map((films) => said(films[0]))).size < all.length) bad.push('a span is there twice');
  if (bad.length) throw Error(`no set: ${[...new Set(bad)].join('; ')}`);
  const rest = [...reserves], shown = [], passed = [];
  for (let films of spans) {
    for (;;) {
      const same = pairsOf(films).map(([a, b]) => [a, b, twins(a, b)]).find((x) => x[2]);
      if (!same) break;
      passed.push({ span: where(films[0]), why: `${same[0].name} and ${same[1].name}: ${same[2]}` });
      if (!(films = rest.shift())) throw Error(`no set: ${passed.map((p) => `${p.span.recording} ${p.span.from} to ${p.span.to} s, ${p.why}`).join('; ')}: film the next reserve span and add it with --reserve`);
    }
    shown.push(films);
  }
  return { spans: shown, passed_over: passed };
}

export function set({ spans, reserves = [], out, key }) {
  out = resolve(out); key = resolve(key);
  if (!relative(out, key).startsWith('..')) throw Error('the key lies in the folder that is handed out');
  for (const f of [out, key]) if (existsSync(f)) throw Error(`${f} is there already`);
  const facts = (files) => files.map((f) => { const x = factsOf('', f); return { ...x, name: x.run?.director ?? '' }; });
  const chosen = arrange(spans.map(facts), reserves.map(facts)), told = chosen.spans[0].find((f) => out.toLowerCase().split(/[^a-z0-9]+/).includes(f.name.toLowerCase()));
  if (told) throw Error(`the path ${out} names a director, "${told.name}"`);
  const made = [], part = `${out}.part`; rmSync(part, { recursive: true, force: true });
  try {
    const listed = chosen.spans.map((films, i) => {
      const letters = Object.fromEntries(lot(films).map((f, k) => [LETTERS[k], f])), dir = join(part, `span-${i + 1}`); mkdirSync(dir, { recursive: true });
      for (const [l, f] of Object.entries(letters)) { made.push(join(dir, `${l}.mp4`)); bare(f.file, made.at(-1)); }
      return { folder: `span-${i + 1}`, span: where(films[0]), seconds: films[0].probe.seconds, letters: Object.fromEntries(Object.entries(letters).map(([l, f]) => [l, f.name])), films: Object.fromEntries(films.map((f) => [f.name, kept(f)])) };
    });
    sameSize(made); const now = new Date(); for (const f of made) utimesSync(f, now, now);
    mkdirSync(dirname(key), { recursive: true });
    writeFileSync(key, JSON.stringify({ schema: 'souls-film-set/1', spans: listed, passed_over: chosen.passed_over }, null, 1), { flag: 'wx' });
    renameSync(part, out);
  } catch (e) { rmSync(part, { recursive: true, force: true }); throw e; }
  return { out, spans: chosen.spans.length, films: made.length, passed_over: chosen.passed_over.length };
}

if (isMain(import.meta.url)) {
  const a = process.argv.slice(2), opt = (k) => { const i = a.indexOf(`--${k}`); return i >= 0 ? a[i + 1] : null; }, lists = (k) => a.flatMap((x, i) => (x === `--${k}` ? [String(a[i + 1] ?? '').split(',')] : []));
  if (!lists('span').length || !opt('out') || !opt('key')) { console.error('set.mjs --span <a.mp4,b.mp4,c.mp4> [--span ...] [--reserve <a.mp4,b.mp4,c.mp4> ...] --out <folder> --key <file outside it>'); process.exit(2); }
  // which letter is whose stays in the key: whoever hands the folder over need not know it
  console.log(JSON.stringify(set({ spans: lists('span'), reserves: lists('reserve'), out: opt('out'), key: opt('key') })));
}
