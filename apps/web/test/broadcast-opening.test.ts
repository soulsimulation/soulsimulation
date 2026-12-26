import assert from 'node:assert/strict';
import { test } from 'node:test';
import { WorldBroadcast } from '../src/WorldBroadcast.ts';
import { FIGURE_ALONE, FIGURE_WAIT, FIRST } from '../src/camera/broadcast-opening.ts';
import { fakeStage, loaded } from './broadcast-stage-fake.ts';

// #10979: a Soul whose figure isn't drawn yet waits while there is something else to film; and while a phone builds the
// rest of the world, the camera is at work on the page's first picture.
const scene = { bounds: [-200, -200, 200, 200], levels: [], surfaces: [], obstacles: [], links: [] } as never;
const soul = (x: number, z: number) => ({ p: [x, 0, z], yaw: 0, pitch: 0, roll: 0, activity: 'idle', state: {} });
const human = { kind: 'human' }, hall = [{ id: 'god:hall', label: 'The hall', p: [30, 12, 30] as [number, number, number], target: [0, 2, 0] as [number, number, number], radius: 8 }];
type Hints = NonNullable<ReturnType<NonNullable<WorldBroadcast['hints']>>>;
async function page(ids: string[], hints: () => Partial<Hints>) {
  const b = new WorldBroadcast({ ...fakeStage(), views: () => new Promise(() => {}) }, 7), inner = b as unknown as { choice: { key: string; focus?: string } | null };
  b.hints = () => ({ soulEntity: () => null, eden: false, daylight: .1, ...hints() });
  await loaded(); let tick = 0;
  const frame = Object.fromEntries(ids.map((id, i) => [id, soul(i * 50, 5)])) as never, records = Object.fromEntries(ids.map(id => [id, human])) as never;
  return { b, inner, at: (t: number) => b.sample(frame, records, scene, 100 + tick++, .05, 16 / 9, t, .016) };
}
/** Who is filmed from `from` to `to` s, each once, in order ('' a view, '-' nothing). */
function filmed(p: Awaited<ReturnType<typeof page>>, from: number, to: number) { const out: string[] = []; for (let t = from; t < to; t += .1) { const s = p.at(t), w = !s?.pose ? '-' : p.inner.choice?.focus ?? ''; if (out.at(-1) !== w) out.push(w); } return out; }

test('a Soul marked by a stand-in is not filmed while another is drawn; it is once its figure is there', async () => {
  let late = new Set(['a']); const p = await page(['a', 'b'], () => ({ undrawn: () => late }));
  assert.deepEqual(filmed(p, 0, FIGURE_WAIT - 1).filter(Boolean), ['b']);
  late = new Set(); assert.ok(filmed(p, FIGURE_WAIT, 90).includes('a'));
});

test('nor while a place can be shown; after FIGURE_WAIT s it may be, and with nothing else to film after FIGURE_ALONE s', async () => {
  const p = await page(['a'], () => ({ undrawn: () => new Set(['a']), views: hall }));
  assert.deepEqual(filmed(p, 0, FIGURE_WAIT - .5), [''], 'the hall, with no gap'); assert.ok(filmed(p, FIGURE_WAIT, 90).includes('a'));
  const q = await page(['a'], () => ({ undrawn: () => new Set(['a']) }));
  assert.deepEqual(filmed(q, 0, FIGURE_ALONE - .5), ['-']); assert.ok(filmed(q, FIGURE_ALONE, 15).includes('a'));
});

test('while only the first picture is built the camera moves on it, from where it stands, and films nobody', async () => {
  const eye = [60, 25, 0], target = [0, 3, 0]; let first: Hints['first'] = { eye, target }; const p = await page(['a', 'b'], () => ({ first, views: hall }));
  const s = p.at(0)!; assert.deepEqual([s.pose!.position, s.pose!.target], [eye, target], 'no jump'); assert.equal(p.inner.choice!.key, 'landmark:' + FIRST);
  assert.deepEqual(filmed(p, .1, 22), ['']); const now = p.b.sample({}, {}, scene, 900, .05, 16 / 9, 22, .016)!.pose!.position; assert.ok(Math.hypot(now[0] - eye[0], now[1] - eye[1], now[2] - eye[2]) > 3, 'it moved');
  first = null; assert.ok(filmed(p, 22.1, 60).includes('a'), 'the world is built: the Souls');
});

test('the first picture runs on without a cut when the rest is built', async () => {
  let first: Hints['first'] = { eye: [60, 25, 0], target: [0, 3, 0] }; const p = await page(['a'], () => ({ first, undrawn: () => new Set(['a']), views: hall }));
  let last = p.at(0)!.pose!.position; for (let t = .05; t < 12; t += .05) { if (t > 6) first = null; const q = p.at(t)!.pose!.position; assert.ok(Math.hypot(q[0] - last[0], q[1] - last[1], q[2] - last[2]) < .5, `${t}`); last = q; }
});
