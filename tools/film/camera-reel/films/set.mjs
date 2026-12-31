#!/usr/bin/env node
// camera-reel/films/set.mjs: several directors over several spans, for a person to choose among without knowing which is which (#10944).
//
//   node tools/film/camera-reel/films/set.mjs --span <a.mp4,b.mp4,c.mp4> --span ... [--reserve <a.mp4,b.mp4,c.mp4> ...]
//        --takes <film.mjs's file of takes> --out <folder> --key <file outside it> [--recording <folder> ...]
//   node tools/film/camera-reel/films/set.mjs --takes <file> --declare <director>=<commit> --why <reason>
//
// <out>/span-1/  A.mp4, B.mp4, C.mp4: that span by each director, which is which by a lot of its own for every span. Nothing
//                else is in the folder: it is what the person gets, whole. Every file in it has the same size and time.
// <key>          which letter is whose, the sum of every file handed out (so the key of another run is told from this one's),
//                each film's settings whole, and every span dropped or filmed again, with the director and the reason: two
//                equal films, a take that failed, was not whole or ran out of its turn. The person gets it after choosing.
//
// The films are film.mjs's, with their settings beside them: whose a film is stands there, not on the command line. The same
// directors in every span, seed 1, and each two films of a span are a pair by every rule of pair.mjs. Between spans only the
// recording and the seconds differ. A span in which two directors made the same film, or in which the world stands otherwise
// than by that rule, is passed over for the next reserve.
// --recording  the recordings the films are of. With them a take whose only flaw is that the world stands for a moment is let
//            through if that is the page's own, the same in all films of the span (pair.mjs `pagesOwn`, `STANDS`). The takes
//            file keeps the flaw, and the key says beside it that it was let through, by which rule, and where the world stands.
// --declare  one director may be filmed on the page of another commit (a mend of it that is on its way, say), if that was
//            said in the file of takes before the first take. Main's newest commit in both pages must be the same, and all that
//            director's films must be of that commit. The key holds it; the folder does not, and nothing printed says it.
// Anything else that is wrong ends it, with the reason, and nothing is written. How many spans were dropped or filmed again
// is printed, and in how many of those shown the world stands, without a name, for the person to be told with the films.
import { randomInt } from 'node:crypto';
import { appendFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { isMain } from '../../../lib/is-main.mjs';
import { sumOf } from './film.mjs';
import { bare, differ, factsOf, flaws, kept, pagesOwn, sameSize, STANDS, twins, unlike } from './pair.mjs';
import { readStream, stillIn } from './stream.mjs';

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

/** The one other build said before the first take, `{director, commit, why}`, or null. `takes`: the lines of the file. */
export function declared(takes) {
  const all = takes.filter((l) => l.other_build), first = takes.findIndex((l) => l.take);
  if (!all.length) return null;
  if (all.length > 1) throw Error('no set: more than one other build is declared among the takes');
  if (first >= 0 && takes.indexOf(all[0]) > first) throw Error('no set: the other build was declared after the first take');
  const { director, commit, why } = all[0].other_build;
  if (!director || !/^[0-9a-f]{40}$/.test(commit ?? '') || !why) throw Error('no set: the other build declared names no director, no whole commit or no reason');
  return { director, commit, why };
}
const linesOf = (file) => readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
/** Says it, in a file of takes that has none yet. */
export function declare(file, other_build) {
  if (existsSync(file) && linesOf(file).length) throw Error(`${basename(file)} has lines already: another build is declared before the first take`);
  declared([{ other_build }]);
  mkdirSync(dirname(resolve(file)), { recursive: true }); appendFileSync(file, `${JSON.stringify({ declared: new Date().toISOString(), other_build })}\n`);
}

/** Which spans are shown: `{spans, passed_over}`, or the reason why there is no set. `spans`, `reserves`: lists of a span's films (pair.mjs `factsOf`). `other`: `declared`'s.
 *  `still`: of each recorded stream by its id, the stretches without a part. `let_through`: the spans in which the world stands, and why that passes, shown or not. */
export function arrange(spans, reserves = [], other = null, still = {}) {
  const names = (films) => films.map((f) => f.name).sort().join(', '), bad = [], let_through = [], refused = new Map(), all = [...spans, ...reserves];
  if (!spans.length || spans[0].length < 2 || spans[0].length > LETTERS.length) throw Error('a set is one span or more, of two directors or more');
  for (const films of all) for (const f of films) if (!f.run) throw Error(`${basename(f.file)}: no settings beside it (<film>.run.json)`);
  for (const films of all) {
    const at = said(films[0]);
    if (new Set(films.map((f) => f.name)).size < films.length) bad.push(`${at}: a director is there twice (${names(films)})`);
    if (names(films) !== names(spans[0])) bad.push(`${at}: ${names(films)}, and in the first span ${names(spans[0])}`);
    for (const f of films) if (f.run.seed !== SEED) bad.push(`${at}: ${f.name} has seed ${f.run.seed}, not ${SEED}`);
    if (other) for (const f of films) if (f.name === other.director && f.run.build?.commit !== other.commit) bad.push(`${at}: ${f.name} was filmed on another page (${f.run.build?.commit}) than the one declared for it (${other.commit})`);
    // the flaw is there without the rule and gone with it: no other one is let through
    const stood = films.filter((f) => flaws(f.run).length > flaws(f.run, { stands: true }).length), of = still[films[0].run.recording.stream], own = stood.length && of ? pagesOwn(films, of) : null, stands = !!own;
    if (stood.length && !of) bad.push(`${at}: the recording is not at hand (--recording)`);
    if (own?.not) refused.set(films, own.not.join('; '));
    if (own?.stands) let_through.push({ span: where(films[0]), films: Object.fromEntries(stood.map((f) => [f.name, { sha256: f.sha256, flaws: flaws(f.run) }])), rule: STANDS, stands: own.stands });
    for (const [a, b] of pairsOf(films)) bad.push(...unlike(a, b, { other, stands }).map((x) => `${at}, ${a.name} and ${b.name}: ${x}`));
    for (const f of films) { const first = spans[0].find((x) => x.name === f.name); if (first) bad.push(...differ(first.run, f.run, ['stream', 'from_us', 'from', 'to']).map((x) => `${at}: not as the first span, ${x}`)); }
    if (Math.abs(films[0].probe.seconds - spans[0][0].probe.seconds) > .05) bad.push(`${at}: ${films[0].probe.seconds} s, and the first span ${spans[0][0].probe.seconds}`);
  }
  if (new Set(all.map((films) => said(films[0]))).size < all.length) bad.push('a span is there twice');
  if (bad.length) throw Error(`no set: ${[...new Set(bad)].join('; ')}`);
  const rest = [...reserves], shown = [], passed = [];
  for (let films of spans) {
    for (;;) {
      const same = pairsOf(films).map(([a, b]) => [a, b, twins(a, b)]).find((x) => x[2]);
      if (!same && !refused.has(films)) break;
      passed.push({ span: where(films[0]), why: refused.get(films) ?? `${same[0].name} and ${same[1].name}: ${same[2]}` });
      if (!(films = rest.shift())) throw Error(`no set: ${passed.map((p) => `${p.span.recording} ${p.span.from} to ${p.span.to} s, ${p.why}`).join('; ')}: film the next reserve span and add it with --reserve`);
    }
    shown.push(films);
  }
  return { spans: shown, passed_over: passed, ...(let_through.length ? { let_through } : {}) };
}

/** What became of the takes nobody is shown: `{lost, dropped, again}`. `takes`: the lines
 *  film.mjs wrote (`--takes`); every film given must be among them, or the file is not this set's. `lost`: every take not given
 *  and every span passed over, `[{span, director?, why}]`; `dropped`: how many spans were tried and given up; `again`: how
 *  many were filmed again and then given. */
export function account(takes, given, { passed_over }) {
  const by = new Map(); for (const l of takes) by.set(l.take, { ...by.get(l.take), ...l });
  const all = [...by.values()], sums = new Set(all.map((t) => t.sha256)), unknown = given.flat().find((f) => !sums.has(f.sha256));
  if (unknown) throw Error(`no set: ${basename(unknown.file)} is not among the takes (--takes): they are another set's, or not all`);
  const at = (s) => `${s.recording} ${s.from}`, sumsOf = (l) => new Set(l.flat().map((f) => f.sha256)), theirs = sumsOf(given), over = new Set(passed_over.map((p) => at(p.span))), had = new Set(given.map((films) => at(where(films[0]))));
  const lost = [...passed_over, ...all.filter((t) => !theirs.has(t.sha256)).map((t) => ({ span: { recording: t.recording, from: t.from, to: t.to }, director: t.director, why: t.failed ?? (!t.sha256 ? 'it ended without a word: its turn was over, or it was stopped' : t.flaws?.length ? t.flaws.join('; ') : 'a whole film that was not given to the set') }))];
  const of = [...new Set(lost.map((x) => at(x.span)))], dropped = of.filter((s) => over.has(s) || !had.has(s)).length;
  return { lost, dropped, again: of.length - dropped };
}

export function set({ spans, reserves = [], takes, out, key, recordings = [] }) {
  out = resolve(out); key = resolve(key);
  if (!relative(out, key).startsWith('..')) throw Error('the key lies in the folder that is handed out');
  for (const f of [out, key]) if (existsSync(f)) throw Error(`${f} is there already`);
  const facts = (files) => files.map((f) => { const x = factsOf('', f); return { ...x, name: x.run?.director ?? '' }; });
  const lines = linesOf(takes), other = declared(lines), [main, rest] = [spans.map(facts), reserves.map(facts)], still = Object.fromEntries(recordings.flatMap((r) => readStream(join(r, 'world')).map((g) => [g.id, stillIn(g)]))), chosen = arrange(main, rest, other, still), count = account(lines.filter((l) => l.take), [...main, ...rest], chosen);
  const named = chosen.spans[0].find((f) => out.toLowerCase().split(/[^a-z0-9]+/).includes(f.name.toLowerCase()));
  if (named) throw Error(`the path ${out} names a director, "${named.name}"`);
  const made = [], part = `${out}.part`; rmSync(part, { recursive: true, force: true });
  try {
    const listed = chosen.spans.map((films, i) => {
      const letters = Object.fromEntries(lot(films).map((f, k) => [LETTERS[k], f])), dir = join(part, `span-${i + 1}`); mkdirSync(dir, { recursive: true });
      for (const [l, f] of Object.entries(letters)) { made.push(join(dir, `${l}.mp4`)); bare(f.file, made.at(-1)); }
      return { folder: `span-${i + 1}`, span: where(films[0]), seconds: films[0].probe.seconds, letters: Object.fromEntries(Object.entries(letters).map(([l, f]) => [l, f.name])), films: Object.fromEntries(films.map((f) => [f.name, kept(f)])) };
    });
    sameSize(made); const now = new Date(); for (const f of made) utimesSync(f, now, now);
    for (const s of listed) s.files = Object.fromEntries(Object.keys(s.letters).map((l) => [`${l}.mp4`, sumOf(join(part, s.folder, `${l}.mp4`))]));
    mkdirSync(dirname(key), { recursive: true });
    writeFileSync(key, JSON.stringify({ schema: 'souls-film-set/1', ...(other ? { other_build: other } : {}), ...(chosen.let_through ? { let_through: chosen.let_through } : {}), spans: listed, ...count }, null, 1), { flag: 'wx' });
    renameSync(part, out);
  } catch (e) { rmSync(part, { recursive: true, force: true }); throw e; }
  return { out, spans: chosen.spans.length, films: made.length, dropped: count.dropped, filmed_again: count.again, world_stands_in: chosen.spans.filter((films) => chosen.let_through?.some((l) => JSON.stringify(l.span) === JSON.stringify(where(films[0])))).length };
}

if (isMain(import.meta.url)) {
  const a = process.argv.slice(2), opt = (k) => { const i = a.indexOf(`--${k}`); return i >= 0 ? a[i + 1] : null; }, lists = (k) => a.flatMap((x, i) => (x === `--${k}` ? [String(a[i + 1] ?? '').split(',')] : []));
  if (opt('declare') && opt('takes')) {
    const [director, commit] = opt('declare').split('='); declare(opt('takes'), { director, commit, why: opt('why') });
    process.exit(0);
  }
  if (!lists('span').length || !opt('takes') || !opt('out') || !opt('key')) { console.error('set.mjs --span <a.mp4,b.mp4,c.mp4> [--span ...] [--reserve <a.mp4,b.mp4,c.mp4> ...] --takes <file> --out <folder> --key <file outside it> [--recording <folder> ...]\nset.mjs --takes <file> --declare <director>=<commit> --why <reason>'); process.exit(2); }
  // which letter is whose stays in the key: whoever hands the folder over need not know it
  console.log(JSON.stringify(set({ spans: lists('span'), reserves: lists('reserve'), takes: opt('takes'), out: opt('out'), key: opt('key'), recordings: lists('recording').flat() })));
}
