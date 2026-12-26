// node --test tools/camera-reel/films/films.test.mjs: the recorded stream given out as it was, a film's list, the blind
// pair and the check of a reader's answers (#10944). No browser, no ffmpeg, no world.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { decode } from '../../../apps/web/src/v2-engine/source/profile.ts';
import { cborMap, generationFor, Live, PART_LAG_MS, readStream } from './stream.mjs';
import { cutsOf, shotList, workerClock } from './film.mjs';
import { mergeCuts, minutesOf } from './sheets.mjs';
import { rounds, unlike } from './pair.mjs';
import { brief, faults, paragraph, SCHEMA, testReader, verdict } from './reader.mjs';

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
  assert.equal(live.owed(at(2)), 1, 'the page has yet to ask for the newest part');
  assert.equal(live.answer(part, at(2)).status, 200);
  assert.equal(live.owed(at(2)), null);
  assert.equal(live.answer(`${part}.text`, at(2)).status, 200);
  assert.equal(live.answer(`g/${g.id}/baseline`, at(0)).body.compare(g.baseline), 0);
  assert.equal(live.answer(`g/${'0'.repeat(64)}/1`, at(6)).status, 404);
  const p = decode(live.answer('pointer', at(4)).body);
  assert.equal(Number(p.get(1)), 1);
  assert.equal(Number(p.get(4)), T0 + 2 * HALF);
  assert.ok(Number(p.get(7)) > T0 + 2 * HALF, 'a stretch without parts is said to be still, not late');
  assert.equal(decode(live.answer('pointer', at(2) + 1).body).get(7) === undefined, false);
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

test('the list has what the film shows, and a jump of the picture is a cut whatever the page calls it', () => {
  const r = (t0, t1, cut, soul, eye0, eye1 = eye0) => ({ t0: 1000 + t0, t1: 1000 + t1, cut, souls: [soul], key: 'k', why: 'act', tier: 1, scale: 'M', move: 'still', eye0, eye1, look0: [0, 0, 0], look1: [0, 0, 0] });
  const list = shotList([r(-9, -4, true, 'a', [0, 0, 0]), r(-4, 3, true, 'a', [0, 0, 0], [1, 0, 0]), r(3, 6, false, 'a', [1.1, 0, 0]), r(6, 9, false, 'b', [9, 0, 0]), r(9, 14, true, 'c', [9, 0, 0]), r(14, 20, true, 'a', [0, 0, 0])], { startMs: 1_000_000, seconds: 12, names: { a: 'Ada' } });
  assert.deepEqual(list.map((s) => [s.t0, s.t1, s.of[0], s.cut]), [[0, 3, 'Ada', false], [3, 6, 'Ada', false], [6, 9, 'b', true], [9, 12, 'c', true]]);
  assert.deepEqual(cutsOf(list), [6, 9]);
});

test('sheets: a sheet a minute, a picture every 2 s, one entry a cut', () => {
  assert.deepEqual(minutesOf(180).map((m) => [m.from, m.to, m.pictures]), [[0, 60, 30], [60, 120, 30], [120, 180, 30]]);
  assert.deepEqual(minutesOf(61).length, 1);
  assert.deepEqual(minutesOf(70).at(-1), { from: 60, to: 70, pictures: 5 });
  assert.deepEqual(mergeCuts([3, 9.1], [3.1, 6, 0, 30], 30), [3, 6, 9.1]);
});

test('a pair is one span, seed and light, and the second round has the letters the other way round', () => {
  const probe = { seconds: 30, fps: 30, width: 1280, height: 720 }, run = { from_us: 1, from: 0, to: 30, seed: 1, hour: '12:00', query: 'x=1' };
  assert.deepEqual(unlike({ probe, run }, { probe, run: { ...run, query: 'x=2' } }), []);
  assert.match(unlike({ probe, run }, { probe, run: { ...run, seed: 2 } }).join(), /seed 1 and 2/);
  assert.match(unlike({ probe, run: null }, { probe: { ...probe, seconds: 31 }, run: null }).join(), /length/);
  for (const coin of [0, 1]) { const [a, b] = rounds(['x', 'y'], coin); assert.deepEqual([a.A, a.B], [b.B, b.A]); }
  assert.notDeepEqual(rounds(['x', 'y'], 0), rounds(['x', 'y'], 1));
});

const scene = (from, to, more = {}) => ({ from, to, who: 'one on a bench', moved: 'her hands', responded: 'nobody', attention: 'the fire', follow: true, hidden: 'nothing', ...more });
const answer = (keep, more = {}) => ({ schema: SCHEMA, looked_at: 'sheets', films: { A: [scene(0, 14), scene(14, 30)], B: [scene(0, 30, { follow: false, hidden: 'her face' })] }, keep, why: 'I saw two of them carry something and wanted more.', not_seen: '', ...more });
const key = { rounds: rounds(['x', 'y'], 0), seconds: 30 };

test('the brief names no film and gives every sheet and question', () => {
  const text = brief({ A: { seconds: 30, minutes: [{ file: 'minute-1.png' }], cuts: [3], cut_files: ['cuts-1.png'] }, B: { seconds: 30, minutes: [{ file: 'minute-1.png' }], cuts: [], cut_files: [] } });
  for (const s of ['A/minute-1.png', 'A/cuts-1.png', 'B/minute-1.png', 'who acted', 'What moved', 'Who responded', 'during the wait', 'without explaining text', 'hidden', 'keep watching', SCHEMA]) assert.ok(text.includes(s), s);
  assert.doesNotMatch(text, /director|stories|seed|Broadcast/i);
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
  assert.match(paragraph(kept), /would keep watching "y".*nothing here says anything about timing/s);
  const turned = verdict(key, [answer('A'), answer('A')]);
  assert.deepEqual([turned.keep, turned.turned_with_order], ['no difference', true]);
  assert.match(paragraph(turned), /the order chose/);
  assert.equal(verdict(key, [answer('A'), answer('none')]).keep, 'no difference');
});

test('a reader counts when it keeps every film chosen earlier', () => {
  const v = (k1, k2) => verdict({ ...key, chosen: 'x' }, [answer(k1), answer(k2)]);
  assert.deepEqual(testReader([v('A', 'B'), v('A', 'B')]), { counts: true, agreed: 2, of: 2 });
  assert.deepEqual(testReader([v('A', 'B'), v('A', 'A')]), { counts: false, agreed: 1, of: 2 });
  assert.throws(() => testReader([verdict(key, [answer('A'), answer('B')])]), /--chosen/);
});
