// #10938: how the pictures speaker-shots.ts asks for arrive through the real planner and executor, before anything is wired in.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { FollowPlanner, type View } from './planner/planner.ts';
import type { MemberIn, SubjectIn } from './planner/subject.ts';
import { asBeat, speakerShots, type Body, type Shot, type Way } from './speaker-shots.ts';
import { SpaceMap } from './space-map/space-map.ts';

/** Two who face each other on open ground, and a line every 16 s, each from the other one. */
const two = new Map<string, Body>([['a', { p: [0, 0, 0], front: 0 }], ['b', { p: [1.2, 0, 0], front: Math.PI }]]);
const said = 'ababab'.split('').map((soulId, i) => ({ key: String(i), tick: 20 + i * 320, soulId, name: soulId, text: 'word '.repeat(9) }));
/** Each picture as the stage would hand it on (broadcast-page.ts): the scene kept, `same` while its Souls are in the picture, `close`
 *  for scale C, afresh on its first frame, every cut on screen counted. Which arrived as a cut, and how far the camera went if not. */
function film(way: Way): { shot: Shot; cut: boolean; went: number }[] {
  const { shots } = speakerShots(said, () => ({ bodies: two }), { from: 0, until: 90, tickMs: 50, way }), planner = new FollowPlanner(new SpaceMap()), out: { shot: Shot; cut: boolean; went: number }[] = [];
  let view: View = { eye: [4, 1.5, 4], look: [0.6, 1.2, 0], fov: 40, aspect: 16 / 9 };
  for (let i = shots[0].at * 60; i < 88 * 60; i++) {
    const t = i / 60, shot = shots.find((s) => s.at <= t && t < s.until)!, first = shot !== out.at(-1)?.shot; if (first) out.push({ shot, cut: false, went: 0 });
    const { scene, past } = asBeat(shot, 'talk'), one = (id: string): MemberIn => ({ id, p: two.get(id)!.p, facing: two.get(id)!.front }), ids = shot.kind === 'together' ? shot.must : [shot.lead];
    const input: SubjectIn = { kind: ids.length > 1 ? 'group' : 'soul', members: ids.map(one), direct: true, scene, ...(past ? { company: [one(past)] } : {}), ...(shot.scale === 'C' ? { close: true } : {}), ...(first && shot.scale === 'C' ? { fresh: true } : { same: true }) };
    const pose = planner.update(t, 1 / 60, input, view), now = out.at(-1)!;
    if (pose.cut) { planner.noteCut(t); now.cut = true; } else now.went += Math.hypot(pose.eye[0] - view.eye[0], pose.eye[2] - view.eye[2]);
    view = { ...view, eye: pose.eye, look: pose.look };
  }
  return out;
}

// What is so today; the wiring needs a word for "the conversation asked for this cut" (planner/subject.ts `SubjectIn`), and turns these.
test('today an asked close is a cut only while the limiter has one: at most two in a minute, the others are moves', () => {
  for (const way of ['shoulder', 'near'] as const) {
    const all = film(way), closes = all.filter((x) => x.shot.scale === 'C'), cuts = closes.filter((x) => x.cut);
    for (const x of cuts) assert.ok(cuts.filter((y) => y.shot.at >= x.shot.at && y.shot.at < x.shot.at + 60).length <= 2, way);
    assert.ok(closes.some((x) => !x.cut && x.went > 1), `${way}: some come as a move: ${closes.map((x) => x.cut ? 'cut' : x.went.toFixed(1) + ' m').join(', ')}`);
  }
});
test('today the picture of all, back in the same scene, is never a cut (#5771)', () => { assert.ok(film('near').filter((x) => x.shot.kind === 'together').every((x) => !x.cut)); });
