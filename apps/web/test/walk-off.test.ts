// #12094: whoever walks off as an act ends lowers their arms along an even way. Two moments recorded from a running world (what the page played from,
// one body of it), sixty pictures a second and none left out: a stretch broken off by walking (109.7 cm in one picture before), and a wave with the
// one hand while the other holds a cup (53.6 cm). The legs and the body's place are the walk's own, and so is the arm with the cup.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { HumanViews } from '../../../mars/viewer/app/engine-view/humans.ts';
import * as facingHold from '../../../mars/viewer/app/engine-view/facing-hold.ts';
import type { HeldPictureFactory } from '../../../mars/viewer/app/engine-view/held-projection.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import { RecordedGaitContinuity } from '../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
import { palm, type Arm } from '../../../mars/viewer/app/engine-view/rig.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';

const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
const recorded = JSON.parse(readFileSync(new URL('./fixtures/walk-off.json', import.meta.url), 'utf8')) as Record<'stretch' | 'cup', Take[]>;
const cup: HeldPictureFactory = () => { const object = new THREE.Mesh(new THREE.BoxGeometry(.08, .1, .08), new THREE.MeshBasicMaterial()); return { object, grip: [0, 0, 0], bounds: { min: [-.04, -.05, -.04], max: [.04, .05, .04] }, dispose() { object.geometry.dispose(); } } as never; };

type Picture = { t: number; act: string; walk: number; hands: Record<string, THREE.Vector3>; feet: THREE.Vector3[] };
/** Every picture of the takes, palms and feet from the body's own place; `from`: the first moment shown, s from the takes' start. */
async function drawn(takes: Take[], from = 1): Promise<Picture[]> {
  const body = takes[0].changes.find((c) => c[2] === 'body')![3] as { model: string; params: object }, chunks = takes.map((take) => ({ fromTick: take.startTick, toTick: take.startTick + take.ticks, take }));
  const people = new TakePeople(takes[0], { heldPicture: cup }), humans = (people as unknown as { humans: HumanViews }).humans, gait = new RecordedGaitContinuity(), rig = await kit.template(body.params as never), out: Picture[] = [];
  people.setTemplates([rig]); people.setBodyTemplates(new Map([[body.model, rig]])); humans.facingHold = facingHold;
  try {
    const { dt, startTick } = takes[0], end = takes.length * takes[0].ticks * dt;
    for (let n = 0, t = from; t < end - 1e-6; t = from + ++n / 60) {
      const c = chunks.find((x) => startTick + t / dt < x.toTick)!;
      people.setTake(c.take, gait.offsets(chunks as never, c as never)); people.setWaterHistory(takes); people.show((startTick - c.fromTick) * dt + t, startTick * dt + t);
      const v = (humans as unknown as { views: Map<string, { activity: string; cur: { walkW: number }; arms: Arm[]; legs: { foot: THREE.Object3D }[]; rig: { holder: THREE.Object3D } }> }).views.get('soul')!, h = v.rig.holder; h.updateMatrixWorld(true);
      out.push({ t, act: v.activity, walk: v.cur.walkW, hands: Object.fromEntries(v.arms.map((a) => [a.side > 0 ? 'left' : 'right', h.worldToLocal(palm(a, new THREE.Vector3()))])), feet: v.legs.map((l) => h.worldToLocal(l.foot.getWorldPosition(new THREE.Vector3()))) });
    }
  } finally { people.dispose(); }
  return out;
}
/** The same takes by one who only stands and then walks: no act before it. */
const without = (takes: Take[], act: string) => takes.map((t) => ({ ...t, id: `${t.id}-plain`, changes: t.changes.map((c) => c[2] === 'activity' && c[3] === act ? [c[0], c[1], c[2], 'idle'] : c) })) as Take[];

for (const [name, act, free] of [['a stretch broken off by walking', 'stretch', ['left', 'right']], ['a wave by one who holds a cup', 'cup', ['right']]] as const) test(`${name}: the arms go down evenly, the feet as in any walk`, async (ctx) => {
  const takes = recorded[act], rows = await drawn(takes), plain = await drawn(without(takes, act === 'cup' ? 'wave' : act)), off = rows.findIndex((r) => r.walk >= .01), up = act === 'cup' ? 'wave' : act;
  assert.ok(rows.some((r) => r.act === up) && off > 0 && rows.some((r) => r.act === 'walk'), 'it does the act and walks off');
  for (const side of ['left', 'right'] as const) {
    const way = rows.slice(1).map((r, i) => r.hands[side].distanceTo(rows[i].hands[side])), after = way.slice(off - 6, off + 45), most = Math.max(...after), at = off - 6 + after.indexOf(most) + 1;
    ctx.diagnostic(`${side}: ${(most * 100).toFixed(1)} cm in a picture, at ${rows[at].t.toFixed(3)} s (${rows[at - 1].act} to ${rows[at].act})`);
    if ((free as readonly string[]).includes(side)) assert.ok(most < .13, `${side}: ${most} m in a picture`);
    else { const apart = Math.max(...rows.slice(off).map((r, i) => r.hands[side].distanceTo(plain[off + i].hands[side]))); ctx.diagnostic(`${side}, with the cup: ${(apart * 100).toFixed(1)} cm off a plain walk's`); assert.ok(most < .02, `${side} holds: ${most} m in a picture`); }
  }
  const feet = Math.max(...rows.slice(off + 20).map((r, i) => Math.max(...r.feet.map((p, k) => p.distanceTo(plain[off + 20 + i].feet[k])))));
  ctx.diagnostic(`feet ${(feet * 100).toFixed(1)} cm off a plain walk's`); assert.ok(feet < .002, `feet ${feet} m off a plain walk's`);
});
