import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as THREE from 'three';
import {BODY_RADIUS, FULL_AT, SHOULDER_TURN, WorldShoulderTurn, squeezeOf, type ShoulderSoul} from './WorldShoulderTurn.ts';

const DT = 1 / 60;
const bone = (name: string, parent: THREE.Object3D, x = 0, y = 0, z = 0) => {const b = new THREE.Bone(); b.name = name; b.position.set(x, y, z); parent.add(b); return b;};
/** A standing body (engine yaw 0 faces +X, its left at -Z) with its arms held out to the sides. */
const body = () => {
  const root = new THREE.Group(), hips = bone('Hips', root, 0, .9), abdomen = bone('Abdomen', hips, 0, .1), torso = bone('Torso', abdomen, 0, .2), head = bone('Head', torso, 0, .4);
  const arms = [['L', -1], ['R', 1]].map(([k, s]) => {const u = bone('UpperArm' + k, torso, 0, .3, .2 * (s as number)), l = bone('LowerArm' + k, u, 0, 0, .3 * (s as number)); return [u, l, bone('Wrist' + k, l, 0, 0, .3 * (s as number))];});
  root.updateMatrixWorld(true);
  return {root, hips, abdomen, torso, head, arms};
};
const yawOf = (o: THREE.Object3D) => {const f = new THREE.Vector3(1, 0, 0).applyQuaternion(o.getWorldQuaternion(new THREE.Quaternion())); return Math.atan2(f.z, f.x);};
const soul = (id: string, p: [number, number, number], more: Partial<ShoulderSoul> = {}): ShoulderSoul => ({id, root: null, p, yaw: 0, activity: 'idle', ...more});
/** Draws `n` frames of `souls`, and the upper body's yaw in the last. */
const draw = (life: WorldShoulderTurn, b: ReturnType<typeof body>, souls: ShoulderSoul[], n = 60) => {
  let yaw = 0; for (let i = 0; i < n; i++) {life.apply(souls, DT); yaw = yawOf(b.torso); life.restore();} return yaw;
};
const walker = (b: ReturnType<typeof body>, more: Partial<ShoulderSoul> = {}) => soul('w', [0, 0, 0], {root: b.root, activity: 'walk', ...more});
const near = (a: number, b: number, d: number, m?: string) => assert.ok(Math.abs(a - b) <= d, `${m ?? ''} ${a} is not ${b}`);

test('the radii are the world\'s, class by class', () => {
  const rust = readFileSync(new URL('../../../../v2/crates/replica/src/kinds/sizes.rs', import.meta.url), 'utf8');
  const fn = rust.slice(rust.indexOf('fn radius_mm')), world = [...fn.slice(0, fn.indexOf('\n    }\n')).matchAll(/Size::(\w+) => ([\d_]+)/g)].map(m => [m[1].toLowerCase(), +m[2].replace('_', '') / 1000]);
  assert.deepEqual(Object.fromEntries(world), BODY_RADIUS);
});

test('a walker turns by how near the other is: nothing at the two radii, all of it at three tenths', () => {
  assert.deepEqual([squeezeOf(.57, .56), squeezeOf(.56, .56), squeezeOf(FULL_AT * .56, .56), squeezeOf(0, .56)].map(k => +k.toFixed(9)), [0, 0, 1, 1]);
  let last = -1;
  for (const d of [.56, .42, .28, .168]) {
    const b = body(), yaw = draw(new WorldShoulderTurn(), b, [walker(b), soul('o', [0, 0, d])]);
    near(yaw, SHOULDER_TURN * squeezeOf(d, .56), .01, `at ${d} m`); assert.ok(yaw > last); last = yaw;
  }
  const b = body();
  near(draw(new WorldShoulderTurn(), b, [walker(b), soul('o', [0, 0, -.168])]), -SHOULDER_TURN, .01, 'the other side, the other way');
});

test('a medium body is met from further away', () => {
  const at = (size?: string) => {const b = body(); return draw(new WorldShoulderTurn(), b, [walker(b), soul('o', [0, 0, .6], size ? {size} : {})]);};
  assert.equal(at(), 0); assert.ok(at('medium') > .1);
});

test('the turn eases in and out in about a quarter of a second, and its bones come back exactly', () => {
  const b = body(), life = new WorldShoulderTurn(), me = walker(b), beside = [me, soul('o', [0, 0, .168])], alone = [me, soul('o', [0, 0, 5])];
  const bones = [b.hips, b.abdomen, b.torso, b.head, ...b.arms.flat()], before = bones.map(o => o.quaternion.toArray());
  assert.ok(draw(life, b, beside, 1) < .25 * SHOULDER_TURN, 'no jump in one frame');
  near(draw(life, b, beside, 14), .95 * SHOULDER_TURN, .02);
  assert.ok(draw(life, b, alone, 1) > .7 * SHOULDER_TURN, 'no jump back');
  near(draw(life, b, alone, 14), .05 * SHOULDER_TURN, .03);
  assert.equal(draw(life, b, alone, 90), 0);
  assert.deepEqual(bones.map(o => o.quaternion.toArray()), before);
});

test('the hips and the feet stay, the head looks ahead, and the arms come in unless a thing is in a hand', () => {
  const reach = (more: Partial<ShoulderSoul>) => {
    const b = body(), life = new WorldShoulderTurn(), souls = [walker(b, more), soul('o', [0, 0, .168])];
    draw(life, b, souls); life.apply(souls, DT);
    near(yawOf(b.hips), 0, 1e-9); near(yawOf(b.head), .2 * SHOULDER_TURN, .02);
    const wide = Math.max(...b.arms.map(([u, , w]) => {const a = u.getWorldPosition(new THREE.Vector3()), c = w.getWorldPosition(new THREE.Vector3()); return Math.hypot(a.x - c.x, a.z - c.z);}));
    life.restore(); return wide;
  };
  assert.ok(reach({}) < .3); near(reach({holding: true}), .6, .001);
});

test('nobody else is turned: one who stands, whose hand or load is another\'s, or who is on another floor', () => {
  for (const [why, more, other] of [['stands', {activity: 'idle'}, {}], ['owned', {owned: true}, {}], ['off the view', {offscreen: true}, {}], ['a floor below', {}, {p: [0, -2.6, .168]}]] as [string, Partial<ShoulderSoul>, Partial<ShoulderSoul>][]) {
    const b = body(); assert.equal(draw(new WorldShoulderTurn(), b, [walker(b, more), soul('o', [0, 0, .168], other)]), 0, why);
  }
  // the one passed, drawn too, stays as it was
  const b = body(), o = body(), life = new WorldShoulderTurn(), souls = [walker(b), soul('o', [0, 0, .168], {root: o.root})];
  for (let i = 0; i < 30; i++) {life.apply(souls, DT); assert.equal(yawOf(o.torso), 0); life.restore();}
});

test('one that inches past, slower than a walk is drawn, stays turned; one that stops beside somebody turns back', () => {
  const b = body(), life = new WorldShoulderTurn(), other = soul('o', [0, 0, .25]);
  const step = (x: number, activity: string) => draw(life, b, [soul('w', [x, 0, 0], {root: b.root, activity}), other], 1);
  // as the world let one through a gate: it walks up, then 4 cm each half second, standing between
  let x = -.3; for (; x < -.12; x += .02) step(x, 'walk');
  for (let i = 1; i <= 150; i++) {if (i % 30 === 0) x += .04; const yaw = step(x, 'idle'); if (i > 30) assert.ok(yaw > .5, `frame ${i}: ${yaw}`);}
  let yaw = 0; for (let i = 0; i < 180; i++) yaw = step(x, 'idle');
  near(yaw, 0, .001, 'stopped for three seconds');
  // one who never walked is not turned by being moved a little
  const c = body(), still = new WorldShoulderTurn();
  for (let i = 0; i < 60; i++) assert.equal(draw(still, c, [soul('w', [i * .003, 0, 0], {root: c.root}), other], 1), 0);
});

test('between two, a walker turns to the nearest and keeps to it while they are alike', () => {
  const b = body(), life = new WorldShoulderTurn(); let last: number | null = null;
  for (let i = 0; i < 120; i++) {
    const w = .01 * (i % 2 ? 1 : -1);   // each in turn is a centimetre nearer
    life.apply([walker(b), soul('l', [0, 0, -.25 + w]), soul('r', [0, 0, .25 + w])], DT);
    const yaw = yawOf(b.torso); life.restore();
    if (last !== null && i > 30) assert.ok(Math.sign(yaw) === Math.sign(last) && Math.abs(yaw - last) < .02, `frame ${i}: ${last} to ${yaw}`);
    last = yaw;
  }
});

test('a crowd costs a walker its neighbours alone, not everyone in sight', () => {
  let reads = 0;
  const count = (n: number) => {
    const souls = Array.from({length: n}, (_, i) => {const s = soul(String(i), [(i % 40) * 3, 0, Math.floor(i / 40) * 3], {activity: 'walk', root: body().root}); const p = s.p; Object.defineProperty(s, 'p', {get: () => (reads++, p)}); return s;});
    reads = 0; new WorldShoulderTurn().apply(souls, DT); return reads / n;
  };
  const few = count(40), many = count(800);
  assert.ok(many <= few * 1.5, `${few} reads each among 40, ${many} among 800`);
});
