// node --test tools/camera-reel/films/films.test.mjs: the recorded stream given out as it was, a film's list, the blind
// pair and the check of a reader's answers (#10944). No browser, no ffmpeg, no world.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { decode } from '../../../apps/web/src/v2-engine/source/profile.ts';
import { cborMap, generationFor, givenOut, Live, PART_LAG_MS, readStream, stillIn } from './stream.mjs';
import { cutsOf, encoder, NO_SITE, shotList, momentsOf, within, noted, sumOf, askedOf, builtFrom, directorOf, mainIn, workerAnswers, workerClock, STEP_MS, steadySteps, TICK_US, nothingChosen, unexplained } from './film.mjs';
import { FramePace } from '../../../apps/web/src/broadcast-empty.ts';
import { LiveClock } from '../../../apps/web/src/live-clock.ts';
import { cutPictures, minutesOf } from './sheets.mjs';
import { factsOf, flaws, rounds, sameSize, twins, unlike, cameraIn, pagesOwn } from './pair.mjs';
import { account, arrange, declare, declared, lot, set } from './set.mjs';
import { brief, check, faults, hand, paragraph, SCHEMA, testReader, verdict } from './reader.mjs';

const T0 = 1_700_000_000_000_000, HALF = 500_000, sha = (b) => createHash('sha256').update(b).digest();
/** A world's folder with the recovery records of `generations`, each a list of parts' ends (half seconds after T0). */
function recorded(t, generations) {
  const dir = mkdtempSync(join(tmpdir(), 'films-')), at = join(dir, 'store/stream-recovery/w/w-0/0/objects');
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(at, { recursive: true });
  const put = (b) => { const h = sha(b); writeFileSync(join(at, h.toString('hex')), b); return h; }, none = Buffer.alloc(0);
  for (const [g, ends] of generations.entries()) {
    const words = put(Buffer.from([0x81, g])), baseline = cborMap([[1, 3], [2, sha(Buffer.from('header'))], [9, g]]);
    const seed = put(cborMap([[1, Buffer.from('header')], [4, baseline], [9, words]]));
    put(cborMap([[1, seed], [2, none], [3, none], [4, 0], [5, none], [6, none], [7, none]]));   // the generation's start: no part
    ends.forEach((end, n) => put(cborMap([[1, seed], [2, none], [3, sha(Buffer.from([n]))], [4, n], [5, put(cborMap([[1, n], [2, T0 + (end - 1) * HALF], [3, T0 + end * HALF]]))], [6, put(Buffer.from([0x82, g, n]))], [7, none]])));
  }
  return dir;
}

test('a pointer is canonical CBOR of whole numbers and bytes, and leaves out what is unknown', () => {
  const m = decode(cborMap([[8, Buffer.from([1, 2])], [1, 23], [2, 500_000], [4, T0], [7, null], [5, 300], [6, 40]]));
  assert.deepEqual([...m.keys()].map(Number), [1, 2, 4, 5, 6, 8]);
  assert.deepEqual([1, 2, 4, 5, 6].map((k) => Number(m.get(k))), [23, 500_000, T0, 300, 40]);
  assert.deepEqual([...m.get(8)], [1, 2]);
});

test('the recorded stream is put in order, and a span is asked of the generation that holds all of it', (t) => {
  const gens = readStream(recorded(t, [[1, 2, 3, 4], [5, 6]]));
  assert.deepEqual(gens.map((g) => g.parts.map((p) => p.n)), [[0, 1, 2, 3], [0, 1]]);
  assert.equal(generationFor(gens, T0, T0 + 4 * HALF), gens[0]);
  assert.throws(() => generationFor(gens, T0 + HALF, T0 + 6 * HALF), /SOULS_STREAM_GENERATION_PARTS=0/);
  assert.throws(() => readStream(tmpdir() + '/no-such-world'), /no copy of its live stream/);
});

test('the origin of then has only what the world had written by then', (t) => {
  const [g] = readStream(recorded(t, [[1, 2, 6]])), live = new Live(g), at = (halves) => (T0 + halves * HALF) / 1000 + PART_LAG_MS;
  const part = `g/${g.id}/1`;
  assert.equal(live.answer(part, at(2) - 1).status, 404, 'a part is not there before its time');
  assert.equal(live.known(at(2) - 1), T0 + HALF);
  assert.equal(live.known(at(2)), T0 + 2 * HALF, 'how far a page knows the world by then');
  assert.equal(live.answer(part, at(2)).status, 200);
  assert.equal(live.answer(`${part}.text`, at(2)).status, 200);
  assert.equal(live.answer(`g/${g.id}/baseline`, at(0)).body.compare(g.baseline), 0);
  assert.equal(live.answer(`g/${'0'.repeat(64)}/1`, at(6)).status, 404);
  const p = decode(live.answer('pointer', at(4)).body);
  assert.equal(Number(p.get(1)), 1);
  assert.equal(Number(p.get(4)), T0 + 2 * HALF);
  assert.equal(Number(p.get(7)), T0 + 4 * HALF, 'a stretch without parts is said to be still, not late');
  assert.equal(live.known(at(4)), T0 + 4 * HALF);
  assert.equal(live.quiet(at(5)), T0 + 5 * HALF, 'to where the next part begins');
  assert.equal(live.quiet(at(6) - 1), T0 + 5 * HALF, 'and never past it');
  assert.equal(live.quiet(at(3) - 1), null);
  assert.equal(live.quiet(at(4) - 1), T0 + 3 * HALF, 'every half second');
  assert.equal(decode(new Live(g).pointer(at(1))).get(7), undefined, 'the next part follows at once: nothing was still');
});

test('a worker reads the film\'s clock, not the machine\'s', async () => {
  const said = []; class Channel { constructor() { said.push(this); } }
  const scope = new Function('BroadcastChannel', 'performance', 'globalThis', `const Date=globalThis.Date;${workerClock(5000, true)};return globalThis.Date;`);
  let ms = 100; const D = scope(Channel, { now: () => ms }, { Date });
  ms = 350; assert.equal(D.now(), 5250);
  said[0].onmessage({ data: 9000 }); ms = 9999;
  assert.equal(D.now(), 9000); assert.equal(+new D(), 9000); assert.equal(+new D(7), 7);
});

test('a worker answers the film only after all it was given, and its own script never hears the question', () => {
  const on = [], said = [], heard = [];
  new Function('addEventListener', 'postMessage', workerAnswers)((_, f) => on.push(f), (m) => said.push(m));
  on.push((e) => { heard.push(e.data); said.push({ t: 'tiles' }); });
  for (const data of [{ t: 'part' }, { film: 7 }, null]) { let go = true; for (const f of on) if (go) f({ data, stopImmediatePropagation() { go = false; } }); }
  assert.deepEqual(said, [{ t: 'tiles' }, { film: 7 }, { t: 'tiles' }]); assert.deepEqual(heard, [{ t: 'part' }, null]);
});

test('the list has what the film shows, and a jump of the picture is a cut whatever the page calls it', () => {
  const r = (t0, t1, cut, soul, eye0, eye1 = eye0) => ({ t0: 1000 + t0, t1: 1000 + t1, cut, souls: [soul], key: 'k', why: 'act', tier: 1, scale: 'M', move: 'still', eye0, eye1, look0: [0, 0, 0], look1: [0, 0, 0] });
  const list = shotList([r(-9, -4, true, 'a', [0, 0, 0]), r(-4, 3, true, 'a', [0, 0, 0], [1, 0, 0]), r(3, 6, false, 'a', [1.1, 0, 0]), r(6, 9, false, 'b', [9, 0, 0]), r(9, 14, true, 'c', [9, 0, 0]), r(14, 20, true, 'a', [0, 0, 0])], { startMs: 1_000_000, seconds: 12, names: { a: 'Ada' } });
  assert.deepEqual(list.map((s) => [s.t0, s.t1, s.of[0], s.cut]), [[0, 3, 'Ada', false], [3, 6, 'Ada', false], [6, 9, 'b', true], [9, 12, 'c', true]]);
  assert.deepEqual(cutsOf(list), [6, 9]);
});

test('sheets: a sheet a minute, a picture every 2 s; every cut keeps its own two pictures, however close the next', () => {
  assert.deepEqual(minutesOf(180).map((m) => [m.from, m.to, m.pictures]), [[0, 60, 30], [60, 120, 30], [120, 180, 30]]);
  assert.deepEqual(minutesOf(61).length, 1);
  assert.deepEqual(minutesOf(70).at(-1), { from: 60, to: 70, pictures: 5 });
  assert.deepEqual(cutPictures([1.23, 9.1, 9.13, 9.23], 30, 30), [36, 37, 272, 273, 273, 274, 276, 277]);
  assert.deepEqual(cutPictures([0, 30], 30, 30), []);
});

test('a take that hangs is given up, and one whose encoder dies ends with the reason', { timeout: 20_000 }, async () => {
  await assert.rejects(within(new Promise(() => {}), 20, 'the film'), /the film was not done/);
  assert.equal(await within(Promise.resolve(4), 1000, 'x'), 4);
  const dead = encoder(process.execPath, ['-e', 'console.error("no space");process.exit(3)']);
  await assert.rejects((async () => { for (;;) { await dead.write(Buffer.alloc(1 << 20)); await new Promise((r) => setTimeout(r, 5)); } })(), /ended with 3: no space/);
  await assert.rejects(dead.end(), /ended with 3/);
  const deaf = encoder(process.execPath, ['-e', 'setTimeout(()=>{},60000)']), stuck = (async () => { for (;;) await deaf.write(Buffer.alloc(1 << 20)); })();
  setTimeout(deaf.kill, 100);
  await assert.rejects(stuck, /SIGKILL/);
  await assert.rejects(encoder('no-such-program', []).end(), /ENOENT/);
  const fine = encoder(process.execPath, ['-e', 'process.stdin.resume()']); await fine.write(Buffer.from('x')); await fine.end();
});

test('only what a recording cannot answer is let pass as missing', () => {
  for (const p of ['/__sim/worlds.json', '/__sim/worlds/recorded', '/w/recorded/v1/world/visitors', '/w/recorded/v1/world/seq']) assert.match(p, NO_SITE);
  for (const p of ['/modular/environment/animated-punk.glb', '/w/recorded/asset-view/aa.glb', '/w/recorded/v1/scene']) assert.doesNotMatch(p, NO_SITE);
});

const probe = { seconds: 30, fps: 30, width: 1280, height: 720 };
const run = { schema: 'souls-film/1', recording: { name: 'r', stream: 'aa' }, build: { page: 'p', commit: 'c', main: 'm A thing (#1)' }, query: 'x=1', director: 'today', past: false, from_us: 1, from: 0, to: 30, seed: 1, lead: 40, run_in_s: 5, paced: 1, hour: '12:00', weather: 'clear', size: '1280x720', fps: 30, gl: 'g', browser: '1', pictures: { file: 900, moments: 897, black: 0, step_ms: [33.3, 33.3], uneven: 0 }, parts_late: 0, errors: [], missing: [], names: { a: 'Ada', b: 'Bo' }, souls: [[0, { a: [0, 0, 0], b: [5, 0, 5] }], [5, { a: [1, 0, 0], b: [5, 0, 5] }]] };
const ticks = Array.from({ length: 900 }, (_, i) => 100 + i * 2 / 3);
const both = (b, more, other = ticks) => unlike({ name: 'x', probe, run, ticks }, { name: 'y', probe, run: b === null ? null : { ...run, ...b }, ticks: other }, more).join('; ');

test('a pair differs in its director only, and the second round has the letters the other way round', () => {
  assert.equal(both({ query: 'director=new&x=1', director: 'new', recording: { name: 'a copy', stream: 'aa' } }), '');
  assert.match(both({ seed: 2 }), /seed 1 and 2/);
  assert.match(both({ query: 'x=1&shadows=0' }), /the query besides the director .*shadows/);
  assert.match(both({ query: 'x=2' }), /the query besides the director/);
  for (const [k, v] of [['page', 'q'], ['commit', 'd'], ['main', 'n Another (#2)']]) assert.match(both({ build: { ...run.build, [k]: v } }), new RegExp(`${k} .* and ${v[0]}`));
  assert.match(both({ recording: { name: 'r', stream: 'bb' } }), /stream aa and bb/);
  assert.match(both({ souls: [run.souls[0], [5, { a: [1, 0, 0], b: [5, 0, 8] }]] }), /at 5 s Bo stands 3.0 m apart/, 'a page that left a Soul behind');
  assert.match(both({ souls: [run.souls[0], [5, { a: [1, 0, 0] }]] }), /at 5 s only one of them shows Bo/);
  assert.match(both({ souls: undefined }), /where their Souls stand is not known/);
  assert.equal(both({}, {}, ticks.map((t) => t + 1e-4)), '', 'the page\'s own arithmetic');
  assert.match(both({}, {}, ticks.map((t, i) => t + (i === 700 ? .5 : 0))), /other moments of the world, up to 25 ms apart/, 'one picture is enough');
  for (const other of [null, ticks.slice(1), ticks.map((t, i) => (i === 3 ? null : t))]) assert.match(both({}, {}, other), /moments of their pictures are not known/);
  assert.match(both({ eye: '1,2,3' }), /eye null and 1,2,3|eye undefined and 1,2,3/);
  assert.match(both({ lead: 60, browser: '2' }), /lead 40 and 60; browser 1 and 2/);
  assert.match(unlike({ name: 'x', probe, run }, { name: 'y', probe: { ...probe, seconds: 31 }, run }).join(), /length/);
  for (const coin of [0, 1]) { const [a, b] = rounds(['x', 'y'], coin); assert.deepEqual([a.A, a.B], [b.B, b.A]); }
  assert.notDeepEqual(rounds(['x', 'y'], 0), rounds(['x', 'y'], 1));
});

test('a take that is not whole makes no pair, and the reason is said', () => {
  assert.deepEqual(flaws(run), []);
  for (const [b, why] of [[{ parts_late: 2 }, /y: 2 parts of the stream came late/], [{ errors: ['TypeError'] }, /y: the page had errors: TypeError/], [{ missing: ['/m.glb'] }, /y: files were missing: .m.glb/], [{ paced: .94 }, /y: its page looked for what is in the camera's way in 94 % of the pictures only/], [{ paced: undefined }, /in an unknown share of the pictures only/], [{ past: true }, /replay/],
    [{ pictures: { file: 900, moments: 600, black: 0 } }, /only 600 of 900/], [{ pictures: { file: 880, moments: 880, black: 0 } }, /880 pictures for 900/], [{ pictures: { file: 900, moments: 900, black: 3 } }, /3 pictures are black/], [{ pictures: { ...run.pictures, step_ms: [0, 66.7], uneven: 9 } }, /unevenly 9 times .0 to 66.7 ms/], [{ build: undefined }, /name no build/], [{ hour: null }, /y: its light is not set/], [{ build: { page: 'p', commit: null, main: null } }, /which commit its page was built from is not known.*no commit of main/],
    [{ query: 'x=1&director=storys' }, /its page ran today, and was asked for storys/], [{ director: undefined }, /a director it did not name/], [{ schema: 'x' }, /not film.mjs's/]]) assert.match(both(b), why);
  assert.match(both(null), /only one has its settings/);
  const bare = { name: 'x', probe, run: null };
  assert.match(unlike(bare, bare).join(), /only a pair chosen earlier may do without/);
  assert.deepEqual(unlike(bare, bare, { known: true }), []);
});

test('two sides that are one film, one director or one picture all through are no contest', () => {
  const track = [[1, 0, 0, 0, 5, 0, 0], [2, 1, 0, 0, 5, 0, 0]], side = (query, more = {}) => ({ run: { query, director: askedOf(query) ?? 'today' }, track, ...more }), off = [track[0], [2, 1, 0, .5, 5, 0, 0]];
  assert.match(twins(side(''), side('director=today', { track: off })), /both are today's/);
  assert.match(twins(side(''), side('director=new')), /the same from the same places/);
  assert.equal(twins(side(''), side('director=new', { track: off })), null);
  assert.match(twins({ sha256: 'a' }, { sha256: 'a' }), /one film/);
  assert.equal(twins({ sha256: 'a' }, { sha256: 'b' }), null);
});

/** A span's films by `names`; `eyes`: where each one's camera stands. */
const span = (from, names = ['today', 'new', 'plain'], eyes = [0, 1, 2], more = {}) => names.map((name, i) => ({ name, file: `${from}-${name}.mp4`, sha256: `${from}${name}`, probe, ticks, track: ticks.map((t) => [t, eyes[i], 0, 0, 5, 0, 0]),
  run: { ...run, from, to: from + 30, from_us: from, director: name, query: name === 'today' ? 'x=1' : `x=1&director=${name}`, ...more } }));

test('a set has every two of a span\'s films a pair, and a span with two alike is passed over for the next reserve', () => {
  const [one, two, alike, spare, spare2] = [span(0), span(100), span(200, undefined, [0, 3, 3]), span(300), span(400)];
  assert.deepEqual(arrange([one, two]), { spans: [one, two], passed_over: [] });
  const got = arrange([one, alike, two], [span(500, undefined, [4, 4, 0]), spare, spare2]);
  assert.deepEqual(got.spans.map((f) => f[0].run.from), [0, 300, 100]);
  assert.deepEqual(got.passed_over.map((p) => [p.span.from, p.why]), [[200, 'new and plain: they show the same from the same places all through'], [500, 'today and new: they show the same from the same places all through']]);
  assert.throws(() => arrange([one, alike]), /r 200 to 230 s, new and plain.*film the next reserve/);
  assert.throws(() => arrange([one, span(100, ['today', 'new'])]), /new, today, and in the first span new, plain, today/);
  assert.throws(() => arrange([span(0, ['today', 'new', 'new'])]), /a director is there twice/);
  assert.throws(() => arrange([span(0, undefined, undefined, { seed: 2 })]), /today has seed 2, not 1/);
  assert.throws(() => arrange([one, span(100, undefined, undefined, { build: { ...run.build, page: 'q' } })]), /not as the first span, page p and q/);
  assert.throws(() => arrange([one, [...two.slice(0, 2), { ...two[2], run: { ...two[2].run, parts_late: 1 } }]]), /100 to 130 s, today and plain: plain: 1 parts of the stream came late/);
  assert.throws(() => arrange([one, one]), /a span is there twice/);
  assert.throws(() => arrange([[{ file: 'x.mp4', run: null }, one[0]]]), /no settings beside it/);
});

test('one other build for one director counts if it was declared before the first take, and nothing else does', (t) => {
  const [sha, wrong] = ['b'.repeat(40), 'e'.repeat(40)], other = { director: 'today', commit: sha, why: 'mended for the next release' };
  const on = (films, build, who = 'today') => films.map((f) => (f.name === who ? { ...f, run: { ...f.run, build: { ...f.run.build, ...build } } } : f)), theirs = { page: 'q', commit: sha };
  const [one, two] = [on(span(0), theirs), on(span(100), theirs)];
  assert.deepEqual(arrange([one, two], [], other).spans, [one, two]);
  assert.deepEqual(arrange([[...one].reverse(), two], [], other).passed_over, [], 'whichever is named first');
  assert.throws(() => arrange([one, two]), /today and new: page q and p; .*commit b+ and c/, 'not declared');
  assert.throws(() => arrange([one], [], { ...other, commit: wrong }), /today was filmed on another page/);
  assert.throws(() => arrange([one, span(100)], [], other), /100 to 130 s: today was filmed on another page \(c\)/, 'in every span');
  assert.throws(() => arrange([one, on(span(100), { ...theirs, page: 'r' })], [], other), /not as the first span, page q and r/);
  assert.throws(() => arrange([on(one, theirs, 'new')], [], other), /new and plain: page q and p/, 'for one director only');
  assert.throws(() => arrange([on(span(0), { ...theirs, main: 'n Another (#2)' })], [], other), /today and new: main m A thing \(#1\)|today and new: main n Another/);
  assert.throws(() => arrange([one.map((f) => (f.name === 'today' ? { ...f, run: { ...f.run, hour: '13:00' } } : f))], [], other), /hour 13:00 and 12:00/, 'all else as before');
  const dir = mkdtempSync(join(tmpdir(), 'films-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  const file = join(dir, 'takes.jsonl'), read = () => readFileSync(file, 'utf8').trim().split('\n').map((l) => JSON.parse(l)), take = { take: 'a', began: 'x' };
  declare(file, other); assert.deepEqual(declared(read()), other);
  assert.throws(() => declare(file, other), /has lines already/);
  assert.deepEqual([declared([...read(), take]), declared([take])], [other, null]);
  assert.throws(() => declared([take, ...read()]), /after the first take/);
  assert.throws(() => declared([...read(), ...read()]), /more than one/);
  for (const k of ['director', 'commit', 'why']) assert.throws(() => declare(join(dir, 'y'), { ...other, [k]: '' }), /names no/);
});

test('a take in which the world stands for a moment passes only where that is the page\'s own, the same in all films of the span', () => {
  const step = 1 / 1.5;
  /** A span whose world stands in the pictures `at` + 1 to `at` + n and is then drawn on from there; `eye`: where a camera stands in picture i. */
  const film = (stands, eyes = [() => 0, () => 1, () => 2], per = () => stands, cuts = () => []) => span(0).map((f, k) => {
    const t = [...ticks]; for (const [at, n] of per(k)) for (let i = at + 1; i < t.length; i++) t[i] -= step * Math.min(n, i - at);
    const m = momentsOf(t, 1000 / 30);
    return { ...f, ticks: t, track: t.map((x, i) => [x, eyes[k](i), 0, 0, 5, 0, 0]), list: { cuts: cuts(k) }, run: { ...f.run, pictures: { ...f.run.pictures, uneven: m.uneven, moments: m.moments } } };
  });
  const three = [[200, 3], [400, 2], [600, 4]], rest = (films, at = three) => ({ aa: at.map(([i]) => { const to = Math.round(films[0].ticks[i] * TICK_US); return [to - 500_000, to]; }) });
  const got = (films, still = rest(films)) => arrange([films], [], null, still);
  const ok = film(three), passed = got(ok);
  assert.deepEqual(passed.let_through[0].stands.map((x) => [x.pictures, x.ms, x.camera.new]), [[[201, 203], 100, 'rests'], [[401, 402], 66.7, 'rests'], [[601, 604], 133.3, 'rests']]);
  assert.match(passed.let_through[0].films.new.flaws.join(), /goes on unevenly 9 times/, 'the flaw is kept beside it');
  assert.equal(got([...span(0)], {}).let_through, undefined);
  assert.throws(() => got(ok, {}), /recording is not at hand.*goes on unevenly/);
  /** Refused, and so passed over: with no reserve there is no set, with one it is shown instead. */
  const refused = (films, why, still = rest(films)) => { assert.throws(() => got(films, still), why); const r = arrange([films], [span(300)], null, still); assert.match(r.passed_over[0].why, why); assert.deepEqual([r.spans[0][0].run.from, r.let_through], [300, undefined]); };
  const one = film(three, undefined, (k) => (k === 1 ? three : [])); assert.match(pagesOwn(one, rest(ok).aa).not.join(), /the world stands at other pictures in today and new/);
  assert.throws(() => arrange([one], [span(300)], null, rest(ok)), /they show other moments of the world/, 'that is a fault of the tool or the machine, and no reserve hides it');
  refused(film([...three, [800, 2]]), /the world stands 4 times, 3 at most/, rest(film([...three, [800, 2]]), [...three, [800, 2]]));
  refused(film([[200, 6]]), /stands for 200 ms at 6.70 s, 150 at most/);
  refused(ok, /stands at 20.03 s, and no stretch without a part/, rest(ok, three.slice(0, 2)));
  refused(ok, /no stretch without a part ends within the second before/, { aa: rest(ok).aa.map(([a, b]) => [a - 1_100_000, b - 1_100_000]) });
  const goes = (i) => i / 10;
  const tied = (i) => goes(i - [200, 400, 600].reduce((n, at, k) => n + Math.min([3, 2, 4][k], Math.max(0, i - at)), 0));
  refused(film(three, [goes, (i) => tied(i) + 1, () => 2]), /the camera stops with the world at 6.70 s: new; .*at 20.03 s: new(:|$)/);
  assert.deepEqual(got(film(three, [goes, () => 1, () => 2])).let_through[0].stands[2].camera, { today: 'moves', new: 'rests', plain: 'rests' }, 'that is how directors differ');
  refused(film(three, undefined, undefined, (k) => (k === 2 ? [20.07] : [])), /with a cut in one film and none in another/);
  assert.equal(got(film(three, undefined, undefined, () => [20.07])).let_through[0].stands[2].camera.new, 'cuts', 'a cut in all of them');
  assert.throws(() => got(ok.map((f, k) => (k ? f : { ...f, run: { ...f.run, parts_late: 1 } }))), /today: 1 parts of the stream came late/, 'no other flaw passes with it');
  const jump = film(three).map((f) => { const t = f.ticks.map((x, i) => (i > 700 ? x + 1 : x)); return { ...f, ticks: t, run: { ...f.run, pictures: { ...f.run.pictures, uneven: 10 } } }; });
  refused(jump, /a step that is no stand of the world/);
  assert.deepEqual(stillIn({ parts: [{ from: 0, to: 5 }, { from: 5, to: 9 }, { from: 8, to: 12 }, { from: 20, to: 25 }] }), [[12, 20]]);
});

test('a camera that stops with the world is told from one that rests, goes on or slows down by itself', () => {
  // the world goes on by `part` of a step in the stand's first picture and by none in the others, as in the films
  const world = (n, part) => { const t = [0]; for (let i = 1; i < 200; i++) t.push(t[i - 1] + (i < 100 || i >= 100 + n ? 1 : i === 100 ? part : 0) * 31 / 50); return t; };
  const says = (n, part, eye, cuts = [], look = () => 0) => { const t = world(n, part); return cameraIn({ track: t.map((x, i) => [x, ...[eye(x / .62, i), 0, 0].map((v) => +v.toFixed(2)), +look(x / .62, i).toFixed(2), 0, 0]), list: { cuts }, run: { fps: 1000 / 31 } }, { from: 100, to: 99 + n }); };
  for (const n of [1, 2, 3, 4]) for (const part of [0, .12, .53, .7]) {
    for (const v of [.05, .1, .4]) assert.equal(says(n, part, (w) => w * v), n - part < .02 / v ? 'moves' : 'stops', `tied to the world, ${n} pictures, ${part} of a step first, ${v} m a picture`);
    assert.equal(says(n, part, (w, i) => i * .1), 'moves', 'goes on by the clock');
    assert.equal(says(n, part, (w, i) => (i < 104 ? -((104 - i) ** 2) * .006 : 0)), 'moves', 'slows down by itself, to rest');
    assert.equal(says(n, part, (w, i) => 3 * Math.log(1 + i / 100)), 'moves', 'and to a slower pace');
    assert.equal(says(n, part, () => 3), 'rests');
    assert.equal(says(n, part, () => 3, [], (w) => w * .1), 'stops', 'a pan');
  }
  assert.equal(says(3, .5, (w, i) => w * .1 + (i >= 98 ? 40 : 0), [98 * .031]), 'stops', 'the pace is that of its own shot');
  assert.equal(says(3, .5, (w, i) => w * .1 + (i >= 101 ? 40 : 0), [101 * .031]), 'cuts');
});

test('a film whose settings are another\'s, or name no sum, is refused', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'films-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  const film = (n) => join(dir, `${n}.mp4`), put = (n, settings) => writeFileSync(`${film(n)}.run.json`, JSON.stringify(settings));
  const settings = ['x', 'y'].map((n) => { writeFileSync(film(n), n); for (const k of ['list', 'track']) writeFileSync(`${film(n)}.${k}.json`, `["${n}${k}"]`); return { ...run, sha256: sumOf(film(n)), beside: { list: sumOf(`${film(n)}.list.json`), track: sumOf(`${film(n)}.track.json`) } }; });
  put('x', settings[1]); put('y', settings[0]);
  for (const n of ['x', 'y']) assert.throws(() => factsOf('', film(n)), /are of another film/);
  put('x', { ...settings[0], beside: settings[1].beside }); assert.throws(() => factsOf('', film('x')), /are of another list/);
  put('x', { ...settings[0], beside: { ...settings[0].beside, track: undefined } }); assert.throws(() => factsOf('', film('x')), /no sum of its track/);
  put('x', run); assert.throws(() => factsOf('', film('x')), /no sum of its film/);
  put('x', settings[0]); assert.throws(() => factsOf('', film('x')), (e) => !/settings/.test(e.message), 'its own are let through, to where the picture is read');
});

test('every take leaves a word, and what nobody is shown is in the key and in the count, whoever failed', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'films-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  const file = join(dir, 'takes.jsonl'), what = (from, director) => ({ recording: 'r', from, to: from + 30, director }), read = () => readFileSync(file, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
  const [one, two, alike, spare] = [span(0), span(100), span(200, undefined, [0, 3, 3]), span(300)], given = [one, two, alike, spare];
  for (const films of given) for (const f of films) await noted(file, what(f.run.from, f.name), async () => ({ run: { ...f.run, sha256: f.sha256 } }));
  assert.deepEqual(account(read(), [one, two], arrange([one, two])).lost.length, 6, 'films that were not given');
  const chosen = arrange([one, alike], [two, spare]);
  assert.deepEqual([account(read(), given, chosen).dropped, account(read(), given, chosen).again], [1, 0]);
  await assert.rejects(noted(file, what(0, 'new'), async () => { throw Error('Broadcast did not choose the picture for 4 of 30 s'); }), /did not choose/);
  await noted(file, what(100, 'plain'), async () => ({ run: { ...run, parts_late: 2, sha256: 'late' } }));
  writeFileSync(file, `${JSON.stringify({ take: 'cut', began: 'x', ...what(400, 'new') })}\n`, { flag: 'a' });
  const got = account(read(), given, chosen);
  assert.deepEqual([got.dropped, got.again], [2, 2]);
  assert.deepEqual(got.lost.map((l) => [l.span.from, l.director, l.why]), [[200, undefined, 'new and plain: they show the same from the same places all through'], [0, 'new', 'Broadcast did not choose the picture for 4 of 30 s'], [100, 'plain', '2 parts of the stream came late'], [400, 'new', 'it ended without a word: its turn was over, or it was stopped']]);
  assert.throws(() => account(read().slice(2), given, chosen), /0-today.mp4 is not among the takes/);
});

test('the command itself, run as a process, notes a whole take and a failed one, and ends', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'films-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  // only the filming is stubbed: the rest of film.mjs, and what it loads, is as it is
  const hooks = join(dir, 'stub.mjs'), takes = join(dir, 'takes.jsonl'), real = { ...run, sha256: 'aa' };
  writeFileSync(hooks, `import { registerHooks } from 'node:module';
registerHooks({ load(url, context, next) { const m = next(url, context); if (!url.endsWith('/films/film.mjs')) return m;
  const at = 'async function take(', source = String(m.source); if (!source.includes(at)) throw Error('nothing to stub');
  return { ...m, source: source.replace(at, () => 'async function take(o) { if (o.from === 7) throw Error("no picture"); return { run: ' + ${JSON.stringify(JSON.stringify(real))} + ', list: [] }; }\\nasync function unused(') }; } });`);
  const go = (from) => spawnSync(process.execPath, ['--import', hooks, fileURLToPath(new URL('./film.mjs', import.meta.url)), '--recording', join(dir, 'r'), '--from', `${from}`, '--to', '30', '--query', 'director=new', '--takes', takes, '--out', join(dir, 'x.mp4')], { encoding: 'utf8', timeout: 60_000 });
  const whole = go(0); assert.equal(whole.status, 0, whole.stderr); assert.equal(JSON.parse(whole.stdout).pictures.file, 900);
  const failed = go(7); assert.equal(failed.status, 1, failed.stderr); assert.match(failed.stderr, /no picture/);
  const lines = readFileSync(takes, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
  assert.deepEqual(lines.map(({ take, began, ...l }) => l), [{ recording: 'r', from: 0, to: 30, director: 'new' }, { sha256: 'aa', flaws: flaws(real) }, { recording: 'r', from: 7, to: 30, director: 'new' }, { failed: 'no picture' }]);
  assert.deepEqual([lines[0].take === lines[1].take, lines[1].take === lines[2].take], [true, false]);
});

test('the letters are drawn by lot, every order as likely, and the key is never in what is handed out', () => {
  const orders = new Set(); for (const a of [0, 1, 2]) for (const b of [0, 1]) orders.add(lot(['x', 'y', 'z'], (n) => (n === 3 ? a : b)).join(''));
  assert.equal(orders.size, 6);
  for (const key of ['set/key.json', 'set/span-1/key.json']) assert.throws(() => set({ spans: [], out: 'set', key }), /the key lies in the folder/);
});

test('the page says which director it runs, not its address', () => {
  assert.equal(askedOf('weather=rain&director=new'), 'new'); assert.equal(askedOf(''), null);
  assert.equal(directorOf({ picker: {}, storiesFirst: false }), 'today');
  assert.equal(directorOf({ picker: {}, storiesFirst: true }), 'stories');
  const b = (facts) => ({ picker: { name: 'new', world: () => facts }, storiesFirst: false });
  assert.equal(directorOf(b({ facts: { version: 3 } })), 'new');
  for (const none of [{ facts: { version: 0 } }, { facts: {} }, {}, null]) assert.deepEqual([directorOf(b(none)), directorOf(b(none), false)], ['new without facts, so today', 'new']);
  assert.equal(directorOf({ storiesFirst: true }), 'unknown'); assert.equal(directorOf({ picker: {}, storiesFirst: false, stage: null }), 'unknown', 'who directs comes with the camera\'s code');
});

test('both films of a round are as long as each other in bytes, by a box players pass over', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'films-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const [a, b] of [[100, 4000], [50, 50], [57, 50]]) {
    const files = [a, b].map((n, i) => { const f = join(dir, `${i}`); writeFileSync(f, Buffer.alloc(n, 7)); return f; }); sameSize(files);
    assert.equal(statSync(files[0]).size, statSync(files[1]).size);
    for (const [i, n] of [a, b].entries()) { const box = readFileSync(files[i]).subarray(n); assert.equal(box.readUInt32BE(), box.length); assert.equal(box.toString('latin1', 4, 8), 'free'); assert.ok(box.subarray(8).every((x) => x === 0)); assert.ok(readFileSync(files[i]).subarray(0, n).every((x) => x === 7)); }
  }
});

const scene = (from, to, more = {}) => ({ from, to, who: 'one on a bench', moved: 'her hands', responded: 'nobody', attention: 'the fire', follow: true, hidden: 'nothing', ...more });
const answer = (keep, more = {}) => ({ schema: SCHEMA, looked_at: 'sheets', films: { A: [scene(0, 14), scene(14, 30)], B: [scene(0, 30, { follow: false, hidden: 'her face' })] }, keep, why: 'I saw two of them carry something and wanted more.', not_seen: '', ...more });
const key = { rounds: rounds(['x', 'y'], 0), seconds: 30 };

test('the brief says the same of both films, and not how either was made or how often it cuts', () => {
  const text = brief({ seconds: 70, minutes: 2 });
  for (const s of ['A/minute-2.png', 'B/minute-2.png', 'who acted', 'What moved', 'Who responded', 'during the wait', 'without explaining text', 'hidden', 'keep watching', SCHEMA]) assert.ok(text.includes(s), s);
  assert.doesNotMatch(text, /director|stories|seed|Broadcast|jump|\bcuts?\b(?! off)/i);
  const [a, b] = ['A', 'B'].map((l) => text.split('\n').find((x) => x.startsWith(`- **${l}**`)).replaceAll(l, '_'));
  assert.equal(a, b);
});

/** A pair's folder as pair.mjs leaves it, without the films' contents. */
function made(t, more = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'films-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const r of [1, 2]) for (const l of ['A', 'B']) { mkdirSync(join(dir, 'pair', `round-${r}`, l), { recursive: true }); writeFileSync(join(dir, 'pair', `round-${r}`, l, 'minute-1.png'), ''); writeFileSync(join(dir, 'pair', `round-${r}`, `${l}.mp4`), `${r}${l}`); writeFileSync(join(dir, 'pair', `round-${r}`, 'BRIEF.md'), 'read'); }
  writeFileSync(join(dir, 'pair/key.json'), JSON.stringify({ ...key, films: { main: { sha256: 'm' }, new: { sha256: 'n' } }, rounds: rounds(['main', 'new'], 0), ...more }));
  return dir;
}
test('a reader gets a copy of its round alone, away from the key, and its answer is found there', (t) => {
  const dir = made(t), pair = join(dir, 'pair'), copies = [1, 2].map((r) => hand(pair, r, join(dir, 'readers')));
  assert.deepEqual(readdirSync(copies[0]).sort(), ['A', 'A.mp4', 'B', 'B.mp4', 'BRIEF.md']);
  assert.match(basename(copies[0]), /^films-[0-9a-f]{6}$/);
  assert.equal(readFileSync(join(copies[1], 'A.mp4'), 'utf8'), '2A');
  assert.throws(() => hand(pair, 1, join(pair, 'x')), /a key lies above/);
  assert.throws(() => hand(pair, 1, join(dir, 'street-main')), /names the film "main"/);
  assert.throws(() => hand(join(made(t, { proof: true }), 'pair'), 1, join(dir, 'readers')), /given to no reader/);
  assert.equal(check(pair).counts, false);
  writeFileSync(join(copies[0], 'answer.json'), JSON.stringify(answer('A'))); writeFileSync(join(copies[1], 'answer.json'), JSON.stringify(answer('B')));
  assert.equal(check(pair).keep, 'main');
  assert.ok(existsSync(join(pair, 'verdict.json')));
});

test('an answer counts only when it tells both films whole', () => {
  assert.deepEqual(faults(answer('A'), 30), []);
  assert.match(faults(answer('A', { films: { A: [scene(0, 14)], B: [scene(0, 30)] } }), 30).join(), /A: told up to 14 s of 30/);
  assert.match(faults(answer('A', { films: { A: [scene(0, 10), scene(18, 30)], B: [scene(0, 30, { who: ' ' })] } }), 30).join(), /begins at 18 s.*who is empty/);
  assert.match(faults(answer('both', { why: 'better' }), 30).join(), /keep is not.*why says nothing/);
  assert.deepEqual(faults(null, 30).length, 1);
  assert.equal(verdict(key, [answer('A'), null]).counts, false);
});

test('a film is kept when both readers keep it; an answer that turns with the order is no difference', () => {
  const kept = verdict(key, [answer('B'), answer('A')]);
  assert.equal(kept.keep, 'y');
  assert.deepEqual(kept.films.y.map((f) => f.followed_share), [0, 1]);
  assert.match(paragraph(kept), /would keep watching "y".*One pair proves nothing.*nothing here says anything about timing/s);
  const turned = verdict(key, [answer('A'), answer('A')]);
  assert.deepEqual([turned.keep, turned.turned_with_order], ['no difference', true]);
  assert.match(paragraph(turned), /the order chose/);
  assert.equal(verdict(key, [answer('A'), answer('none')]).keep, 'no difference');
});

test('a reader counts with three different known pairs all right, or five with one wrong, and with nothing less', () => {
  const v = (n, right = true) => verdict({ ...key, chosen: 'x', films: { x: { sha256: `${n}` }, y: { sha256: `${n}'` } } }, right ? [answer('A'), answer('B')] : [answer('A'), answer('A')]), counts = (...vs) => testReader(vs).counts;
  assert.equal(counts(v(1), v(2), v(3)), true);
  assert.deepEqual(testReader([v(1)]), { counts: false, agreed: 1, of: 1, why: '1 of at least 3 different pairs' });
  assert.match(testReader([v(1), v(1), v(1)]).why, /there twice/);
  assert.equal(counts(v(1), v(2), v(3, false)), false);
  assert.equal(counts(v(1), v(2), v(3), v(4, false)), false);
  assert.equal(counts(v(1), v(2), v(3), v(4), v(5, false)), true);
  assert.equal(counts(v(1), v(2), v(3), v(4, false), v(5, false)), false);
  assert.throws(() => testReader([verdict(key, [answer('A'), answer('B')])]), /--chosen/);
});

test('a time in which Broadcast chose nothing is told from one in which something else had the camera', () => {
  const c = (t, key) => ({ t: 1000 + t, key }), idle = nothingChosen([c(-5, 'a'), c(4, ''), c(6, 'b'), c(6, 'b'), c(9, '')], { startMs: 1e6, seconds: 10 });
  assert.deepEqual(idle, [[4, 6], [9, 10]]);
  const shots = [{ t0: 0, t1: 6 }, { t0: 6, t1: 8.97 }];
  assert.equal(unexplained(shots, idle, 10), 0.03);
  assert.equal(unexplained(shots, [], 10), 1.03);
  assert.equal(unexplained([{ t0: 2, t1: 5 }], [], 10), 7, 'nor is a late beginning hidden');
});

test('how evenly the world goes on from picture to picture is measured', () => {
  assert.deepEqual([momentsOf([0, .62, 1.24, 1.86]).step_ms, momentsOf([0, .62, 1.24, 1.86]).uneven], [[31, 31], 0]);
  assert.deepEqual([momentsOf([0, 1, 1, 3]).step_ms, momentsOf([0, 1, 1, 3]).moments, momentsOf([0, 1, 1, 3]).uneven], [[0, 100], 3, 3]);
});

test('the page\'s Broadcast looks for what is in its camera\'s way at every step of a film, however long its page has been open', () => {
  for (const start of [80_000.1, 3_600_000, 1.79e12]) {
    const looks = (ms) => { const p = new FramePace(); return Array.from({ length: 3750 }, (_, i) => p.frame((start + ms(i)) / 1000)).filter((v) => !v).length; };
    assert.equal(looks((i) => i * STEP_MS), 0);
    assert.ok(looks((i) => Math.round(i * 1000 / 30)) > 3700, 'at 30 a second it does not');
  }
});

test('every part is given out as long after its half second, unless it tells of something later', () => {
  const ms = (us) => (T0 + us) / 1000, part = (from, to) => ({ from: T0 + from, to: T0 + to });
  assert.equal(givenOut(part(0, HALF)), ms(HALF) + PART_LAG_MS);
  assert.equal(givenOut(part(0, HALF + 150_000)), ms(HALF) + PART_LAG_MS);
  assert.equal(givenOut(part(0, HALF + 850_000)), ms(HALF + 850_000) + 100, 'never before it could be known');
});

test('however late the page loaded, its playhead goes on by the same steps from where the film\'s Broadcast begins, to the last digit', () => {
  const start = 35_965_652_456, runs = [-1, -.4, 0, .01, .7, 3, 5, 12].map((late) => {
    const c = new LiveClock(), steps = []; c.tick = start - late * 20;
    let at = 0; const step = (ms) => { const was = c.tick; c.step((ms - at) / 1000, start + ms / 50, 20, null, null); at = ms; return c.tick - was; };
    steadySteps().forEach(step); const stepped = at;
    for (let i = 1; i <= 90_000 / STEP_MS; i++) steps.push(step(stepped + i * STEP_MS));
    return { off: Math.abs(c.tick - start - at / 50), steps: steps.join() };
  });
  assert.equal(new Set(runs.map((r) => r.steps)).size, 1);
  // (it stays off by what the last digit of so great a tick leaves of each step: 7e-5 of a tick at 31 ms, 1e-5 at 33 and 34, the same in every film)
  assert.ok(Math.max(...runs.map((r) => r.off)) < 1e-4, 'five thousandths of a millisecond');
});

test('the note says which commit of main a page contains, whatever was committed on top of it', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'films-git-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (who, ...a) => { const r = spawnSync('git', ['-C', dir, '-c', 'user.name=x', '-c', 'user.email=x@example.invalid', ...a], { encoding: 'utf8', env: { ...process.env, GIT_COMMITTER_NAME: who } }); assert.equal(r.status, 0, r.stderr); return r.stdout.trim(); };
  git('x', 'init', '-q'); assert.equal(mainIn(dir), null);
  const landed = (git('GitHub', 'commit', '-q', '--allow-empty', '-m', 'A thing (#12)'), git('x', 'rev-parse', 'HEAD'));
  git('Someone', 'commit', '-q', '--allow-empty', '-m', 'More of it (#13)'); git('GitHub', 'commit', '-q', '--allow-empty', '-m', 'Merge main');
  assert.equal(mainIn(dir), `${landed} A thing (#12)`);
});

test('the note names the commit a page was built from, not the one its checkout stands at when it is filmed', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'films-git-')); t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (at, ...a) => { const r = spawnSync('git', ['-C', dir, '-c', 'user.name=x', '-c', 'user.email=x@example.invalid', ...a], { encoding: 'utf8', env: { ...process.env, GIT_COMMITTER_DATE: `${at} +0000` } }); assert.equal(r.status, 0, r.stderr); return r.stdout.trim(); };
  const T = 1_700_000_000, commit = (at, what) => { mkdirSync(join(dir, 'tools'), { recursive: true }); for (const f of ['page.ts', 'tools/film.mjs']) writeFileSync(join(dir, f), what); git(at, 'add', '-A'); git(at, 'commit', '-q', '-m', what); return git(at, 'rev-parse', 'HEAD'); };
  git(T, 'init', '-q'); const [one, two] = [commit(T, 'one'), commit(T + 100, 'two')];
  assert.deepEqual([-1, 50, 150].map((s) => builtFrom(dir, (T + s) * 1000)), [null, one, two]);
  git(T + 200, 'checkout', '-q', one);
  assert.deepEqual([150, 250].map((s) => builtFrom(dir, (T + s) * 1000)), [two, one], 'an older commit checked out later');
  writeFileSync(join(dir, 'tools/film.mjs'), 'mine'); assert.equal(builtFrom(dir, (T + 250) * 1000), one, 'the tool is no part of the page');
  writeFileSync(join(dir, 'page.ts'), 'mine'); assert.equal(builtFrom(dir, (T + 250) * 1000), null, 'no commit holds this page');
});
