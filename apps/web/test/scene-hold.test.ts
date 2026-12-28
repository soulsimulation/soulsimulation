// #10946: the calm picture of a scene the viewer stays on (scene-hold.ts).
import test from 'node:test';
import assert from 'node:assert/strict';
import { besides, goingRound, HOLD, otherSide, SceneHold, type HeldView, type HoldFrame } from '../src/scene-hold.ts';
// (the cases below were written with these times; the pace itself: scene-room.test.ts, #11512)
Object.assign(HOLD, { least: 15, quiet: 30 });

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
});
test('little happens: a shot has 30 s', () => { const f = film({ quiet: true }); f.play(8, from(0), 'cut'); f.play(40, from(60), 'cut'); assert.ok(f.seen.filter((r) => r.t < HOLD.quiet - .1).every((r) => r.view.position[0] === 5)); assert.deepEqual(f.last(), from(60)); });
test('hidden, walked off, or measured as empty: the view is lost and left at once; a post that passes is none', () => {
  const hid = film({ way: () => false }); hid.play(4, from(0), 'cut'); hid.play(4, from(30), 'cut'); let k = 0; hid.play(.5, from(30), null, { sees: () => false }); assert.ok(!hid.seen.slice(1).some((r) => r.cut));
  hid.play(1, from(30)); const rows = hid.play(3, from(30), null, { sees: () => { k++; return false; } }); assert.equal(rows.filter((r) => r.cut).length, 1); assert.ok(rows.findIndex((r) => r.cut) <= 21);
  const off = film({ way: () => false }); off.play(4, from(0), 'cut'); off.play(2, from(30), 'cut'); assert.equal(off.play(3, from(30, 5, [20, 1, 0]), null, { at: [20, 1, 0] }).filter((r) => r.cut).length, 1);
  const empty = film(); empty.play(4, from(0), 'cut'); empty.h.lose(); assert.equal(empty.play(1, from(30), 'cut')[0]!.cut, true);
});
test('the planner gives a shot up after 1 s: it stands its 2.5 s while its people are seen, then one cut; hidden or empty, it is left at once', () => {
  const cuts = (say: (f: ReturnType<typeof film>) => void, more: Partial<HoldFrame> = {}) => { const f = film(); f.play(1, from(0), 'cut', { walks: true }); say(f); f.play(5, from(120), 'cut', { walks: true, ...more }); return f.seen.slice(1).filter((r) => r.cut).map((r) => Math.round(r.t * 10) / 10); };
  const [at, ...more] = cuts((f) => f.h.lose(true)); assert.ok(at! >= HOLD.shot && at! < HOLD.shot + .2, `${at}`); assert.deepEqual(more, []);
  for (const other of [cuts((f) => f.h.lose(true), { sees: () => false }), cuts((f) => { f.h.lose(true); f.h.lose(); }), cuts((f) => { f.h.lose(); f.h.lose(true); })]) assert.ok(other[0]! < 1.2, `${other}`);
});
test('they walk off from a camera that stands, still seen: that shot too has its 2.5 s, then it is left', () => {
  const f = film(); f.play(.4, from(0), 'cut'); f.play(.05, from(120), 'cut');
  for (let i = 1; i < 80; i++) { const x = -i * .4; f.play(.05, from(120, 5, [x, 1, 0]), null, { at: [x, 1, 0], walks: true }); }
  const cut = f.seen.slice(1).filter((r) => r.cut).map((r) => r.t); assert.ok(cut[0]! >= HOLD.shot && cut[0]! < HOLD.shot + .2, `${cut}`);
});
test('a planner whose camera goes round them by itself, with no cut: a little way in a shot, softly slowed, then it stands its time', () => {
  const f = film(); f.play(1, from(0), 'cut'); for (let i = 0; i < 600; i++) f.play(.05, from(i * .6)); const deg = f.seen.map((r) => Math.atan2(r.view.position[2], r.view.position[0]) * 180 / Math.PI);
  const at = (t: number) => deg[f.seen.findIndex((r) => r.t >= t)]!; assert.ok(at(14.9) < 28 && at(14.9) > 17, `${at(14.9)}`); assert.ok(Math.abs(at(14.9) - at(6)) < .5, 'it stands'); const shot = f.seen.filter((r) => r.t < 14.9); assert.ok(shot.slice(1).every((r) => !r.cut)); assert.ok(jump(shot) < .1);
  const steps = deg.slice(1).map((d, i) => Math.abs(d - deg[i]!)).slice(0, 280); assert.ok(Math.max(...steps.slice(1).map((d, i) => Math.abs(d - steps[i]!)).slice(30)) < .2, 'never stopped dead');
});
test('another Soul stands before them in Broadcast\'s own view: the shot\'s time is up and it stands, till that view is free; hidden in both, it goes on', () => {
  const before = (x: (v: HeldView) => boolean) => { const f = film(); f.play(4, from(0), 'cut'); f.play(1, from(60), 'cut', { covered: x }); return { f, rows: f.play(26, from(60), null, { covered: x }) }; }, there = (v: HeldView) => v.position[0] < 4.9;
  const { f, rows } = before(there); assert.ok(rows.every((r) => r.view.position[0] === 5)); assert.ok(f.play(8, from(60)).at(-1)!.view.position[0] < 3); assert.ok(before(() => true).rows.at(-1)!.view.position[0] < 3);
});
test('they turn their back to it: after 3 s it goes to the view that has a face, but not twice within 10 s; no such view, or a glance: it stands', () => {
  // (they look along +x, then along -x: `to`, in degrees, is where they look)
  const faces = (to: number) => (v: HeldView) => Math.cos(Math.atan2(v.position[2], v.position[0]) - to * Math.PI / 180), first = (rows: { own: boolean; view: HeldView }[], x: HeldView) => rows.findIndex((r) => Math.hypot(...r.view.position.map((p, i) => p - x.position[i]!)) > .02) / 20;
  for (const quiet of [false, true]) { const f = film({ quiet }); f.play(1, from(0), 'cut', { faces: faces(0) }); f.play(1, from(100), 'cut', { faces: faces(0) }); const at = first(f.play(8, from(100), null, { faces: faces(180) }), from(0)); assert.ok(at >= 3 && at < 4, `${at}`); }
  const g = film(); g.play(1, from(0), 'cut', { faces: faces(0) }); g.play(1, from(20), 'cut', { faces: faces(0) }); assert.equal(first(g.play(8, from(20), null, { faces: faces(180) }), from(0)), -1 / 20, 'their back from there too');
  const h = film(); h.play(1, from(0), 'cut', { faces: faces(0) }); h.play(1, from(100), 'cut', { faces: faces(0) }); assert.equal(first(h.play(2.5, from(100), null, { faces: faces(180) }), from(0)), -1 / 20); assert.equal(first(h.play(2.5, from(100), null, { faces: faces(0) }), from(0)), -1 / 20);
  // (one who dances turns every 4 s, and the planner always has the face: no way is clear, so each change is a cut)
  const d = film({ way: () => false, quiet: true }); d.play(1, from(0), 'cut', { faces: faces(0) }); const cuts: number[] = []; for (let i = 0; i < 240; i++) { const to = Math.floor(i / 16) % 2 ? 180 : 0; for (const r of d.play(.25, from(to), i % 16 ? null : 'cut', { faces: faces(to) })) if (r.cut) cuts.push(r.t); }
  assert.ok(cuts.length >= 2, `${cuts}`); for (let i = 1; i < cuts.length; i++) assert.ok(cuts[i]! - cuts[i - 1]! >= HOLD.turns, `${cuts}`);
});
test('they walk through between where the camera comes from and where it goes, during the slow move: it goes on round them the way it began, with no leap', () => {
  for (const side of [1, -1]) { const f = film(); f.play(15, from(0), 'cut'); f.play(.6, from(100 * side), 'cut'); assert.ok(f.last().position[0] < 5 || f.play(.3, from(100 * side)).length > 0); let x = 0;
    for (let i = 0; i < 160; i++) { x = Math.min(1, x + .05 / 3); f.play(.05, from(100 * side), null, { at: [3.4 * x, 1, 4 * x * side], walks: true }); }
    assert.ok(f.seen.slice(1).every((r) => !r.cut)); assert.ok(jump(f.seen) < .5, `${jump(f.seen)} m`); assert.deepEqual(f.last(), from(100 * side)); }
});
test('they walk through the very place the slow move goes to: the camera stands, and cuts once they are off; no leap without a cut', () => {
  const f = film(); f.play(15, from(0), 'cut'); f.play(1, from(100), 'cut'); const to = from(100).position; let x = 0; for (let i = 0; i < 80; i++) { x += .05 / 3; f.play(.05, from(100), null, { at: [to[0]! * x + .04, 1, to[2]! * x], walks: true }); }
  assert.ok(f.seen.slice(1).filter((r) => r.cut).length <= 1); assert.ok(jump(f.seen) < .3, `${jump(f.seen)} m`);
});
test('hidden during the slow move, or measured as empty: the move is left within its second', () => {
  const f = film(); f.play(8, from(0), 'cut'); f.play(8, from(60), 'cut'); assert.ok(f.seen.at(-1)!.own); const hid = f.play(3, from(60), null, { sees: () => false }), at = hid.findIndex((r) => r.cut); assert.ok(at >= 0 && at <= 21, `${at}`);
  const g = film(); g.play(8, from(0), 'cut'); g.play(8, from(60), 'cut'); g.h.lose(); assert.equal(g.play(.1, from(60))[0]!.cut, true);
});
test('in a fast car: Broadcast\'s own shots go on, cuts and all, and no camera is left standing', () => {
  const f = film({ fast: true }); f.play(4, from(0), 'cut'); const rows = f.play(8, from(60), 'cut'); assert.ok(rows.every((r) => !r.own)); assert.deepEqual(rows.filter((r) => r.cut).length, 1); assert.deepEqual(rows[0]!.view, from(60)); assert.ok(f.play(2, from(70), 'framing').every((r) => !r.cut));
  const g = film(); g.play(4, from(0), 'cut'); g.play(2, from(60), 'cut'); assert.ok(g.seen.at(-1)!.own); assert.equal(g.play(1, from(60), null, { fast: true }).at(-1)!.own, false);
});
test('another side of a ride: far round and nearer or farther by turns, slowly where the way is free, else by a cut, else not at all', () => {
  const here = { azimuth: 0, near: 1 }, yes = () => true, a = otherSide(here, yes, yes)!; assert.equal(a.near, .65); assert.ok(a.lasts >= 6 && Math.abs(a.azimuth) >= 1); assert.equal(otherSide({ ...a }, yes, yes)!.near, 1);
  assert.ok(otherSide(here, (s) => s.azimuth <= 0, yes)!.azimuth < 0); assert.equal(otherSide(here, yes, () => false)!.lasts, 0); assert.equal(otherSide(here, (s) => Math.abs(s.azimuth) > 1, yes)!.lasts, 0); assert.equal(otherSide(here, () => false, yes), null);
  assert.deepEqual(goingRound(here, a, 1), { azimuth: a.azimuth, near: a.near }); assert.equal(besides([1, 1, 0], [0, 0, 0], [2, 0, 0]), 1); assert.equal(besides([4, 0, 0], [0, 0, 0], [2, 0, 0]), 2);
});
test('it turns after somebody who moves a little; a walker\'s own travelling shots go on as they are', () => {
  const f = film(); f.play(4, from(0), 'cut'); f.play(1, from(30), 'cut'); const rows = f.play(3, from(30), null, { at: [0, 1, 1.5] }); assert.ok(Math.abs(rows.at(-1)!.view.target[2] - 1.5) < .05); assert.deepEqual(rows.at(-1)!.view.position, from(0).position);
  const w = film({ walks: true }); w.play(4, from(0), 'cut'); assert.ok(w.play(4, from(3), 'framing').every((r) => !r.own));
});
test('hidden, and Broadcast\'s own view shows them no better: the camera stands, also when it is hidden on its slow way there; once that view shows them it goes at once', () => {
  const hold = new SceneHold(), at = (deg: number): HeldView => ({ position: [7 * Math.cos(deg * Math.PI / 180), 1.6, 7 * Math.sin(deg * Math.PI / 180)], target: [0, 1, 0], fov: 45 }); let t = 0;
  const play = (s: number, deg: number, f: { sees?: boolean; blind?: boolean | null; cut?: boolean } = {}) => { let cuts = 0; for (let i = 0; i < s * 20; i++) { t += .05; cuts += +hold.step({ now: t, dt: .05, view: at(deg), change: f.cut && !i ? 'cut' : null, at: [0, 1, 0], walks: false, quiet: false, blind: f.blind, sees: () => f.sees ?? true, way: () => true }).cut; } return cuts; };
  play(1, 0); play(5, 90, { cut: true }); assert.equal(play(20, 90, { sees: false, blind: true }), 0); assert.equal(play(3, 90, { sees: false, blind: null }), 0); assert.equal(play(1.2, 90, { sees: false, blind: false }), 1);
  play(1, 180, { cut: true }); play(15, 180, { blind: false }); assert.ok(!hold.still, 'on its way'); assert.equal(play(10, 180, { sees: false, blind: true }), 0); assert.ok(hold.still);
});
test('the lens belongs to the shot: a slow move keeps it, and it stands there until the next cut; where that would crop them, a cut', () => {
  const lens = (v: HeldView, fov: number): HeldView => ({ ...v, fov }), f = film(); f.play(8, lens(from(0), 40), 'cut'); const rows = f.play(30, lens(from(40), 34), 'cut');
  assert.ok(rows.every((r) => !r.cut && r.view.fov === 40), 'no change of lens without a cut'); assert.deepEqual(f.last().position, from(40).position); assert.ok(rows.at(-1)!.own, 'the page knows that the picture is not Broadcast\'s own');
  // (another beat from the same place, with no cut: it stands; Broadcast's camera goes on with a walker: too; hidden there: a cut, and the new shot's own lens)
  assert.ok(f.play(2, lens(from(40), 30), 'framing').every((r) => r.view.fov === 40)); assert.ok(f.play(2, lens(from(45), 30), null, { walks: true }).every((r) => r.view.fov === 40));
  const cut = f.play(3, lens(from(170), 30), 'cut', { sees: () => false }), at = cut.findIndex((r) => r.cut); assert.ok(at > 0); assert.ok(cut.slice(0, at).every((r) => r.view.fov === 40) && cut.slice(at).every((r) => r.view.fov === 30));
  // a much wider lens there (who is whole in it is not in this one), or a much narrower: no move; a cut once the shot has its time
  for (const fov of [50, 20]) { const g = film(); g.play(8, lens(from(0), 40), 'cut'); const all = g.play(20, lens(from(90), fov), 'cut'), i = all.findIndex((r) => r.cut); assert.ok(i > 0); assert.ok(all.slice(0, i).every((r) => r.view.fov === 40 && r.view.position[0] === 5)); assert.equal(all.at(-1)!.view.fov, fov); }
});
test('#11512: a shot whose time is up in the middle of a line waits for its end, some seconds at most', () => {
  for (const [says, t] of [[false, HOLD.least], [true, HOLD.least + HOLD.pause]] as const) { const f = film({ way: () => false, says }); f.play(8, from(0), 'cut'); f.play(30, from(120), 'cut'); assert.equal(Math.round(f.seen.slice(1).find((r) => r.cut)!.t), t); }
});
