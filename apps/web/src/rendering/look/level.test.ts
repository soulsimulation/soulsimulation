import { test } from 'node:test';
import assert from 'node:assert/strict';
import { AdaptiveResolution } from '../../adaptive-resolution.ts';
import { pickQualityTier } from '../../quality-tier.ts';
import { choiceFrom, isSettled, judge, LEVEL_STEPS, levelAsked, LookLevel, remember, remembered, type Choice, type LevelStore, type PageDials } from './level.ts';
import { resolveLook, type LookValues } from './record.ts';

const ALL = LEVEL_STEPS.length, at = (id: string) => LEVEL_STEPS.findIndex((s) => s.id === id) + 1;
const stretch = (ms: number, ...more: number[]) => [...Array<number>(Math.max(8, Math.ceil(1000 / ms))).fill(ms), ...more];
const after = (was: Choice, ...stretches: number[][]) => stretches.reduce((c, s) => judge(c, s, ALL), was);
const memory = (): LevelStore & { all: Record<string, string> } => { const all: Record<string, string> = {}; return { all, getItem: (k) => all[k] ?? null, setItem: (k, v) => { all[k] = v; } }; };

void test('slow stretches take one step each, the first after two of them, and never more than there are', () => {
  const slow = stretch(50); let c = choiceFrom(0); const seen: number[] = [];
  for (let i = 0; i < ALL + 4; i++) { c = judge(c, slow, ALL); seen.push(c.taken); }
  assert.deepEqual(seen, [0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 8, 8]); assert.equal(isSettled(c, ALL), true);
});

void test('one slow moment takes none: a file that comes, a hidden window, a single slow second', () => {
  assert.equal(after(choiceFrom(0), stretch(16.7, 900)).taken, 0); assert.equal(after(choiceFrom(0), stretch(60, 4000), stretch(60, 4000), stretch(60, 4000)).taken, 0, 'a stall says nothing');
  assert.equal(after(choiceFrom(0), stretch(80), stretch(16.7), stretch(80), stretch(16.7)).taken, 0);
  assert.equal(after(choiceFrom(0), stretch(16.7, 90, 90, 90, 90)).taken, 0, 'the usual picture counts, not the slowest');
});

void test('pictures within the limit change nothing, and nothing brings a step back', () => {
  for (const ms of [4, 16.7, 33.4]) assert.equal(after(choiceFrom(0), ...Array<number[]>(20).fill(stretch(ms))).taken, 0, `${ms} ms`);
  let c = after(choiceFrom(0), stretch(50), stretch(50), stretch(50)); assert.equal(c.taken, 2);
  for (let i = 0; i < 60; i++) c = judge(c, stretch(4), ALL); assert.equal(c.taken, 2);
});

void test('once the page has its level it takes five slow stretches in a row to take one more', () => {
  const calm = after(choiceFrom(2), stretch(20), stretch(20), stretch(20)); assert.equal(isSettled(calm, ALL), true); assert.equal(isSettled(choiceFrom(2), ALL), false);
  assert.equal(after(calm, ...Array<number[]>(4).fill(stretch(50))).taken, 2); assert.equal(after(calm, ...Array<number[]>(5).fill(stretch(50))).taken, 3);
});

void test('what the address asks for stays; a picture page takes no step by itself', () => {
  assert.deepEqual(['', '?look=next', '?quality=middle', '?quality=middle&steps=3', '?quality=middle&steps=0', '?quality=middle&steps=99', '?quality=middle&steps=x', '?quality=full', '?shot', '?shot&quality=middle&steps=2'].map((s) => levelAsked(s)), [null, null, ALL, 3, 0, ALL, ALL, 0, 0, 2]);
  const desk = { coarsePointer: false, screen: [1440, 900] as const }; const { reason, ...middle } = pickQualityTier({ ...desk, search: '?quality=middle' }), { reason: _, ...full } = pickQualityTier({ ...desk, search: '' });
  assert.equal(reason, '?quality=middle'); assert.deepEqual(middle, full, 'the page itself is drawn as on any computer');
});

void test('the browser remembers a world\'s last step by its name, for a month, and a broken memory is none', () => {
  const store = memory(); remember(store, 'a', 'shadows', 100); remember(store, 'b', 'air', 120);
  assert.deepEqual([remembered(store, 'a', 130), remembered(store, 'a', 131), remembered(store, 'b', 131), remembered(store, 'c', 131), remembered(store, 'toString', 131)], [at('shadows'), 0, at('air'), 0, 0]);
  remember(store, 'c', 'edges', 140); assert.deepEqual(Object.keys(JSON.parse(store.all['souls.look.level'])), ['b', 'c'], 'what is out of date goes');
  remember(store, 'd', 'a step there is no more', 140); assert.equal(remembered(store, 'd', 140), 0);
  for (const broken of ['{', '[]', 'null', '7', '{"a":null}', '{"a":{"step":3}}']) assert.equal(remembered({ getItem: () => broken, setItem() {} }, 'a', 1), 0, broken);
  assert.equal(remembered(null, 'a', 1), 0); remember(null, 'a', 'air', 1); remember({ getItem: () => null, setItem() { throw Error('full'); } }, 'a', 'air', 1);
});

const WORLD: LookValues = { plants: { kinds: [{ of: 'x', part: 'y', variants: 1, lean: 0, stray: 0, size: 0, rules: [] }], strayPx: 2.8 }, air: { beams: 4, glow: 0.015 }, occlusion: { strength: 2, fine: 0.334 } };
/** A page whose pictures take `ms`, from the moment its world stands. */
function page({ search = '', world = WORLD, full = true, store = memory(), ratio = 1, dials = true }: { search?: string; world?: LookValues; full?: boolean; store?: LevelStore; ratio?: number; dials?: boolean } = {}) {
  const drawn = { ratio, setPixelRatio(r: number) { drawn.ratio = r; } }, points = new AdaptiveResolution(drawn as never, ratio, ratio), edges = { mostSamples: 4 };
  const level = new LookLevel({ search, world: 'w', full, page: dials ? { points, edges } satisfies PageDials : undefined, store }), record = resolveLook(full ? 'full' : 'phone', world); level.dress(record);
  let now = performance.now() + 1000; const taken: string[][] = [];
  const run = (ms: number | (() => number), seconds: number, stands = true) => { for (const end = now + seconds * 1000; now < end;) { level.frame(now, stands); if (level.taken !== (taken.at(-1)?.length ?? 0)) taken.push(level.steps); now += typeof ms === 'number' ? ms : ms(); } };
  return { level, record, run, points, edges, drawn, taken, store };
}

void test('a page that stays slow takes every step, one after the other: air and shade are gone in ten seconds, all is done in twelve', () => {
  const p = page(); let gone = 0, done = 0; p.run(() => { if (p.level.without.size < 2) gone += 60; if (p.level.shadows < 2) done += 60; return 60; }, 15); assert.ok(gone <= 10_000 && done <= 12_000, `${gone} ms, ${done} ms`); assert.equal(p.level.taken, ALL);
  assert.deepEqual(p.taken.map((t) => t.length).slice(1), [3, 4, 5, 6, 7, 8], 'one at a time; the first had nothing to give at one pixel a point');
  assert.deepEqual([p.edges.mostSamples, p.level.shadows, p.record.air.rows, p.record.occlusion.quality, p.record.occlusion.fine], [2, 2, 216, 'lean', 0.25]);
  assert.deepEqual([...p.level.without], ['air', 'occlusion']);
  assert.deepEqual([p.record.air.beams, p.record.air.glow, p.record.occlusion.strength], [4, 0.015, 2], 'the materials are still made for the whole look'); assert.ok(Math.abs(p.record.plants.strayPx - 4.48) < 1e-6);
});

void test('it stops where the page holds its pace, and stays there for the visit and the next', () => {
  const store = memory(), p = page({ store }); p.run(() => p.level.taken >= at('air-coarse') ? 25 : 50, 60); assert.equal(p.level.taken, at('air-coarse')); assert.equal(p.record.occlusion.quality, 'auto');
  p.run(8, 60); assert.equal(p.level.taken, at('air-coarse'));
  const next = page({ store }); assert.equal(next.level.taken, at('air-coarse')); assert.deepEqual([next.record.air.rows, next.edges.mostSamples, next.level.shadows], [216, 2, 1], 'from its first picture');
  next.run(16.7, 30); assert.equal(next.level.taken, at('air-coarse'));
});

void test('nothing is timed before the world stands, nor in its first seconds', () => {
  const p = page(); p.run(200, 60, false); p.run(200, 1.9); assert.equal(p.level.taken, 0); p.run(200, 6); assert.ok(p.level.taken > 0);
});

void test('a pass fades before it is left out, and the numbers of the record come back whole', () => {
  const p = page({ world: { air: { beams: 4 } } }), seen: number[] = []; p.run(() => { if (p.level.taken >= at('air')) seen.push(p.record.air.beams); return 40; }, 12);
  const left = seen.findIndex((v, i) => i > 3 && v === 4), fade = seen.slice(1, left); assert.ok(fade.length > 10); assert.ok(fade.every((v, i) => v > 0 && (!i || v <= fade[i - 1])) && fade.at(-1)! < 0.2, JSON.stringify(fade)); assert.deepEqual([...p.level.without], ['air'], 'and the shade, which this world has not, is passed over');
});

void test('the plants go over little by little', () => {
  const p = page({ world: { plants: WORLD.plants } }), seen: number[] = []; p.run(() => { if (p.record.plants.strayPx !== seen.at(-1)) seen.push(p.record.plants.strayPx); return 40; }, 12);
  assert.ok(seen.length > 10); assert.ok(seen.every((v, i) => !i || (v > seen[i - 1] && v - seen[i - 1] < 0.2)), JSON.stringify(seen)); assert.equal(p.level.without.size, 0);
});

void test('many pixels a point are the first thing given up, for good; a pinned number of them is left alone', () => {
  const p = page({ ratio: 2 }); p.run(() => p.drawn.ratio > 1 ? 60 : 20, 20); assert.deepEqual([p.level.steps, p.drawn.ratio], [['points'], 1]);
  const start = performance.now() + 60_000; for (let t = start; t < start + 60_000; t += 10) p.points.frame(t); assert.equal(p.drawn.ratio, 1, 'the page\'s own rule does not bring them back');
});

void test('while the look finds its step the page draws no fewer pixels than the window has; then as before', () => {
  const p = page(), start = performance.now() + 20_000; for (let t = start; t < start + 20_000; t += 60) p.points.frame(t); assert.equal(p.drawn.ratio, 1);
  p.run(60, 20); assert.equal(p.level.taken, ALL); for (let t = start + 200_000; t < start + 210_000; t += 60 * p.drawn.ratio ** 2) p.points.frame(t); assert.ok(p.drawn.ratio < 1);
});

void test('phones, picture pages and an address that says so take no step; a page without dials still has the others', () => {
  for (const p of [page({ full: false }), page({ search: '?shot' }), page({ search: '?quality=full' })]) { p.run(200, 60); assert.equal(p.level.taken, 0); assert.deepEqual([p.edges.mostSamples, p.level.shadows, p.level.without.size], [4, 1, 0]); }
  const store = memory(); remember(store, 'w', 'shade'); assert.equal(page({ store, search: '?shot' }).level.taken, 0, 'and no memory is read there');
  const forced = page({ search: '?quality=middle&steps=7' }); assert.ok(Math.abs(forced.record.plants.strayPx - 4.48) < 1e-6, 'at once'); forced.run(200, 60); assert.equal(forced.level.taken, 7); assert.equal((forced.store as ReturnType<typeof memory>).all['souls.look.level'], undefined);
  const bare = page({ dials: false }); bare.run(60, 20); assert.equal(bare.level.taken, ALL); assert.equal(bare.record.air.rows, 216);
});

void test('with the look off the page has its own again', () => {
  const p = page({ search: '?quality=middle' }); assert.equal(p.level.without.size, 2); p.level.leave();
  assert.deepEqual([p.edges.mostSamples, p.level.shadows, p.level.without.size, p.points.first], [4, 1, 0, null]);
});
