// #11938: what somebody does at a thing is seen: who drinks at an outlet bends until the mouth is at it, and who watches the stars has the
// arms beside the body, not up in the air. Drawn by the page's own renderer on the real rig.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import * as THREE from 'three';
import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';
import {templateFromGltf} from './people.ts';
import {HumanViews, setHumanGround, type SampledHuman} from './humans.ts';

async function template(height?: number) {
  const loader = new GLTFLoader();
  loader.register(() => ({name: 'at-a-thing-test-material', loadMaterial: async () => new THREE.MeshStandardMaterial()}) as never);
  const root = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public/modular/environment/', import.meta.url));
  const read = async (name: string) => { const b = await readFile(root + '/' + name); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const mesh = await read('animated-casual.mesh.glb'), clips = await read('clips-ual.glb');
  mesh.animations = clips.animations; if (height) mesh.scene.userData.humanoid = {look: {height}};
  return templateFromGltf('casual', mesh);
}
const at = (views: HumanViews, bone: RegExp) => { const out: THREE.Vector3[] = [], seen = new Set<string>(); views.bodyObject('one')!.updateMatrixWorld(true); views.bodyObject('one')!.traverse((o) => { if (bone.test(o.name) && !seen.has(o.name)) { seen.add(o.name); out.push(o.getWorldPosition(new THREE.Vector3())); } }); return out; };
const headOf = (views: HumanViews) => { let head: THREE.Object3D | undefined; views.bodyObject('one')!.updateMatrixWorld(true); views.bodyObject('one')!.traverse((o) => { if (o.name === 'Head') head ??= o; }); assert.ok(head); return head; };

test('who drinks at an outlet bends until the mouth is at it, by the world\'s own times, and stands up again', async () => {
  for (const height of [1.5, 1.75, 1.95]) for (const up of [.3, 1, 1.1, 1.25]) for (const ground of [0, 3]) {
    setHumanGround(() => ground);
    const views = new HumanViews(); views.setTemplates([await template(height)]);
    let stood: THREE.Quaternion | undefined;
    const draw = (age: number) => {
      const span = {activity: 'drink-at', start: 50e6, end: 52.6e6, meets: {contact: 50.8e6, leaves: 52e6, end: 52.6e6, at: [.75, ground + up, 0] as [number, number, number]}}, now = age >= 0 && age < 2.6 ? 'drink-at' : 'idle';
      const one: SampledHuman = {id: 'one', p: [0, ground, 0], yaw: 0, walk: 0, walkDist: 0, activity: now, activityAge: now === 'idle' ? Math.max(0, age - 2.6) : age, ...(age >= 0 ? {gestureSpan: span, gestureSpanTime: (50 + age) * 1e6} : {})};
      views.setFrame([one], 50 + age); views.render(1);
      // the lips from the head's joint as the renderer has them (humans.ts CUP_LIPS), turned as the head is
      const head = headOf(views), q = head.getWorldQuaternion(new THREE.Quaternion()); stood ??= q.clone().invert();
      return head.getWorldPosition(new THREE.Vector3()).add(new THREE.Vector3(.1, .02, 0).multiplyScalar(height / 1.75).applyQuaternion(q.multiply(stood)));
    };
    const says = `${height} m tall, an outlet ${up} m up, on ground at ${ground} m`, upright = draw(-.1), low = up < .5;
    for (const age of [.8, 1.4, 2]) { // (one lower than a back bends is not reached: the mouth stays over it)
      const m = draw(age), off = m.y - ground - up;
      assert.ok(low ? off > .2 && off < .95 : Math.abs(off) < .02, `${says}: at ${age} s the mouth is ${off.toFixed(3)} m off its height`);
      assert.ok(m.x > .3, `${says}: the mouth is ${m.x.toFixed(2)} m before the feet`);
    }
    assert.ok(Math.abs(draw(3.4).y - upright.y) < .05, `${says}: upright again`);
    let was = draw(0), most = 0;
    for (let age = 1 / 60; age < 3.4; age += 1 / 60) { const m = draw(age); most = Math.max(most, m.distanceTo(was)); was = m; }
    assert.ok(most < .05, `${says}: the mouth jumps ${(most * 1000).toFixed(0)} mm in one picture`);
  }
  setHumanGround(() => 0);
});

test('who reads where a thing keeps its books has one open in the hands, though the world says they are empty, and none before or after', async () => {
  const views = new HumanViews(); views.setTemplates([await template()]);
  const book = (activity: string, age: number, now: number) => {
    views.setFrame([{id: 'one', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity, activityAge: age, heldEntries: {entries: [], observedAt: 0}}], now); views.render(1);
    const prop = (views as unknown as {views: Map<string, {prop?: {kind: string; obj: THREE.Object3D}}>}).views.get('one')!.prop;
    if (!prop?.obj.visible) return null;
    const p = prop.obj.getWorldPosition(new THREE.Vector3()); return [prop.kind, Math.min(...at(views, /^Wrist/).map((w) => w.distanceTo(p))) < .3];
  };
  assert.equal(book('idle', 3, 50), null);
  for (const age of [1, 5, 9]) assert.deepEqual(book('read', age, 50 + age), ['book', true], `${age} s`);
  assert.equal(book('operate', .5, 61), null, 'the hand goes back to the shelf without it'); assert.equal(book('idle', 2, 64), null);
});

test('who watches the stars has the arms beside the body or under the head, never up in the air', async () => {
  setHumanGround(() => 0);
  const views = new HumanViews(); views.setTemplates([await template()]);
  for (const age of [1, 3, 9]) {
    views.setFrame([{id: 'one', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'stargaze', activityAge: age}], 50 + age); views.render(1);
    const hands = at(views, /^Wrist/), arms = at(views, /^(UpperArm|LowerArm)/); assert.ok(hands.length >= 2 && arms.length >= 4);
    for (const p of [...hands, ...arms]) assert.ok(p.y < .3, `a hand or an elbow at ${p.y.toFixed(2)} m over the ground`);
  }
});

test('a book comes out of its place in the hand and goes back in it, and nothing is there in one picture', async () => {
  setHumanGround(() => 0);
  const views = new HumanViews(); views.setTemplates([await template()]);
  const hand = (from: number, brings?: [number, number]) => ({hand: 'right' as const, start: from * 1e6, contact: (from + .4) * 1e6, second: (from + 1) * 1e6, end: (from + 1.4) * 1e6, at: [.75, 1.1, 0] as [number, number, number], ...(brings ? {brings: brings.map((t) => t * 1e6)} : {})});
  // the hand goes to the shelf at 100 s and leaves it at 101 s, what it does from then on goes on until the hand goes there again at 110 s, home by 111.4 s
  const draw = (t: number, does: string) => {
    const own = does === 'read', from = own ? 101 : 101.4, out = hand(100, own ? [101, 101.4] : undefined), back = hand(110, own ? [110, 110.4] : undefined);
    const [activity, since, prevActivity, ran] = t < 100 ? ['idle', 80] as const : t < from ? ['operate', 100, 'idle', 20] as const : t < 110 ? [does, from, 'operate', from - 100] as const : t < 111.4 ? ['operate', 110, does, 110 - from] as const : ['idle', 111.4, 'operate', 1.4] as const;
    const formPress = t < 100 ? undefined : t < 102.2 ? [{...out, current: t < from}] : t < 110 ? undefined : t < 112.2 ? [{...back, current: true}] : undefined;
    views.setFrame([{id: 'one', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity, activityAge: t - since, heldEntries: {observedAt: 0, entries: []}, ...(prevActivity ? {prevActivity, prevActivityDuration: ran} : {}), ...(formPress ? {formPress} : {})} as unknown as SampledHuman], t); views.render(1);
    const body = views.bodyObject('one')!, prop = body.children.find((o) => o.visible && o.name === 'activity prop: book') ?? null;
    return {skin: views.meshPoints('one', 1).map((p) => p.p), book: prop && new THREE.Vector3().setFromMatrixPosition(prop.matrixWorld), palm: views.bones('one').one.arms.find((a) => a.side === 'right')!.palm as [number, number, number]};
  };
  const moved = (a: number[][], b: number[][]) => Math.max(...a.map((p, i) => Math.hypot(...p.map((x, j) => x - b[i][j]))));
  for (const does of ['read', 'idle', 'look']) for (const t of [100, 101, 101.4, 110, 111.4]) {
    const step = moved(draw(t - 1e-6, does).skin, draw(t + 1e-6, does).skin); assert.ok(step < .02, `${does}: at ${t} s the body moves ${step.toFixed(3)} m at once`);
    let was = draw(t - 1 / 30, does); for (let k = 0; k <= 30; k++) { const now = draw(t + k / 30, does), far = moved(was.skin, now.skin); was = now; assert.ok(far < .25, `${does}: ${(t + k / 30).toFixed(2)} s: ${far.toFixed(3)} m in one picture`); }
  }
  assert.equal(draw(100.9, 'read').book, null, 'none before the hand leaves the shelf'); assert.equal(draw(110.5, 'read').book, null, 'none once it is back in');
  for (const t of [101.001, 110.399]) { const {book, palm} = draw(t, 'read'); assert.ok(book && book.distanceTo(new THREE.Vector3(...palm)) < .12, `at ${t} s the book is in the hand at the shelf`); assert.ok(book!.x > .4 && Math.abs(book!.y - 1.1) < .25, `at ${t} s it is where the shelf is: ${book!.toArray()}`); }
  let was: THREE.Vector3 | null = null;
  for (let t = 101.001; t < 110.399; t += t > 101.6 && t < 109.9 ? .5 : 1 / 60) { const {book} = draw(t, 'read'); assert.ok(book && book.y > .85, `${t.toFixed(2)} s: the book is ${book?.y.toFixed(2)} m up`); assert.ok(!was || book!.distanceTo(was) < .1, `${t.toFixed(2)} s: the book goes ${was && book!.distanceTo(was).toFixed(3)} m in one picture`); was = book; }
});

test('who drinks from the hand while standing idle leaves the other one down: it does not come to the face as the body looks round', async () => {
  setHumanGround(() => 0);
  const views = new HumanViews(); views.setTemplates([await template()]);
  const draw = (t: number, sip?: number) => {
    views.setFrame([{id: 'one', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'idle', activityAge: t, heldEntries: {observedAt: 0, entries: []}, ...(sip === undefined ? {} : {consumeMove: {start: sip * 1e6, ends: [(sip + .8) * 1e6, (sip + 2) * 1e6, (sip + 2.6) * 1e6], limbs: ['souls:hand-left', 'souls:voice']}})} as unknown as SampledHuman], t); views.render(1);
    return views.bones('one').one.arms.find((a) => a.side === 'right')!.palm[1];
  };
  let up = 0, when = 0; for (let t = 20; t < 120; t += .5) { const y = draw(t); if (y > up) [up, when] = [y, t]; }
  assert.ok(up > 1.3, `standing idle it lifts that hand now and then: ${up.toFixed(2)} m`);
  assert.ok(draw(when, when - 1.4) < 1.1, `while it drinks the hand is down: ${draw(when, when - 1.4).toFixed(2)} m`);
  let was = draw(when - 1.5, when - 1.4); for (let t = when - 1.5; t < when + 1.6; t += 1 / 30) { const y = draw(t, when - 1.4); assert.ok(Math.abs(y - was) < .2, `${(t - when).toFixed(2)} s: ${(y - was).toFixed(3)} m in one picture`); was = y; }
});
