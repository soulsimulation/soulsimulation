// #10946: the calm picture of a scene the viewer stays on (scene-hold.ts).
import test from 'node:test';
import assert from 'node:assert/strict';
import { HOLD, SceneHold, type HeldView, type HoldFrame } from '../src/scene-hold.ts';

type V3 = [number, number, number];
/** A view of somebody at `c` from `deg` round them, `r` m away. */
const from = (deg: number, r = 5, c: readonly number[] = [0, 1, 0]): HeldView => ({ position: [c[0]! + r * Math.cos(deg * Math.PI / 180), 1.6, c[2]! + r * Math.sin(deg * Math.PI / 180)], target: [...c] as V3, fov: 40 });
const film = (over: Partial<HoldFrame> = {}) => {
  const h = new SceneHold(); let t = 0, was: HeldView | null = null; const seen: { t: number; view: HeldView; own: boolean; cut: boolean }[] = [];
  /** `s` seconds of Broadcast showing `view`; its first frame is a `change`. */
  const play = (s: number, view: HeldView, change: HoldFrame['change'] = null, more: Partial<HoldFrame> = {}) => { const rows = []; for (let i = 0; i < s * 20; i++) { t += .05; const r = h.step({ now: t, dt: .05, view, change: i ? null : change, at: [0, 1, 0], walks: false, quiet: false, sees: () => true, way: () => true, ...over, ...more }); rows.push({ t, ...r }); was = r.view; } seen.push(...rows); return rows; };
  return { h, play, seen, last: () => was!, now: () => t };
};
/** The farthest the camera goes in one frame that is no cut, m. */
const jump = (rows: { view: HeldView; cut: boolean }[]) => Math.max(...rows.slice(1).map((r, i) => (r.cut ? 0 : Math.hypot(...r.view.position.map((x, k) => x - rows[i]!.view.position[k]!)))));

test('a planner that cuts to a near angle after 8 s: the shot stands its 15 s, then the camera goes round them, with no cut', () => {
  const f = film(); f.play(8, from(0), 'cut'); f.play(20, from(40), 'cut');
  assert.ok(f.seen.filter((r) => r.t < HOLD.least).every((r) => r.view.position[0] === 5)); assert.ok(f.seen.slice(1).every((r) => !r.cut)); assert.deepEqual(f.last(), from(40)); assert.ok(jump(f.seen) < .12, `${jump(f.seen)}`);
});
test('no clear way: a cut to a clearly other side after 15 s; to a near angle none for a minute', () => {
  const side = film({ way: () => false }); side.play(8, from(0), 'cut'); side.play(20, from(120), 'cut'); assert.deepEqual(side.seen.slice(1).filter((r) => r.cut).map((r) => Math.round(r.t)), [HOLD.least]);
  const near = film({ way: () => false }); near.play(8, from(0), 'cut'); near.play(100, from(30), 'cut'); assert.deepEqual(near.seen.slice(1).filter((r) => r.cut).map((r) => Math.round(r.t)), [HOLD.long]);
  const size = film({ way: () => false }); size.play(8, from(0, 3), 'cut'); size.play(20, from(10, 6), 'cut'); assert.deepEqual(size.seen.slice(1).filter((r) => r.cut).map((r) => Math.round(r.t)), [HOLD.least]);
});
test('little happens: a shot has 30 s', () => { const f = film({ quiet: true }); f.play(8, from(0), 'cut'); f.play(40, from(60), 'cut'); assert.ok(f.seen.filter((r) => r.t < HOLD.quiet - .1).every((r) => r.view.position[0] === 5)); assert.deepEqual(f.last(), from(60)); });
test('hidden, walked off, or measured as empty: the view is lost and left at once; a post that passes is none', () => {
  const hid = film({ way: () => false }); hid.play(4, from(0), 'cut'); hid.play(4, from(30), 'cut'); let k = 0; hid.play(.5, from(30), null, { sees: () => false }); assert.ok(!hid.seen.slice(1).some((r) => r.cut));
  hid.play(1, from(30)); const rows = hid.play(3, from(30), null, { sees: () => { k++; return false; } }); assert.equal(rows.filter((r) => r.cut).length, 1); assert.ok(rows.findIndex((r) => r.cut) <= 21);
  const off = film({ way: () => false }); off.play(4, from(0), 'cut'); off.play(2, from(30), 'cut'); assert.equal(off.play(3, from(30, 5, [20, 1, 0]), null, { at: [20, 1, 0] }).filter((r) => r.cut).length, 1);
  const empty = film(); empty.play(4, from(0), 'cut'); empty.h.lose(); assert.equal(empty.play(1, from(30), 'cut')[0]!.cut, true);
});
test('it turns after somebody who moves a little; a walker\'s own travelling shots go on as they are', () => {
  const f = film(); f.play(4, from(0), 'cut'); f.play(1, from(30), 'cut'); const rows = f.play(3, from(30), null, { at: [0, 1, 1.5] }); assert.ok(Math.abs(rows.at(-1)!.view.target[2] - 1.5) < .05); assert.deepEqual(rows.at(-1)!.view.position, from(0).position);
  const w = film({ walks: true }); w.play(4, from(0), 'cut'); assert.ok(w.play(4, from(3), 'framing').every((r) => !r.own));
});
