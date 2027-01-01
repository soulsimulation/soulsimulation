import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { WorldMovedBodies, type Page, type Scenery } from './WorldMovedBodies.ts';
import { mirrorAt } from './moved-looks.ts';
import type { MovedBody, MovedState } from '../v2-engine/moved-bodies.ts';

const at = (t: number): MovedState => ({ t, x: 1000 + (t % 4000) / 4, y: 0, z: 2000, heading: 90_000, speed: 250, went: t / 4, doing: 'walks', sees: null });
const body = (more: Partial<MovedBody> = {}): MovedBody => ({ id: 'a', kind: 'yard:beetle', look: 'look:made-up', size_mm: [430, 330, 370], seed: 7, at, ...more });
const camera = () => { const c = new THREE.PerspectiveCamera(50, 1, 0.1, 500); c.position.set(1, 3, 8); c.lookAt(1, 0, 2); c.updateMatrixWorld(); return c; };
const soon = () => new Promise((r) => setTimeout(r, 0));

/** A page's file of looks with one made-up look, and what was asked of it. */
function page(make?: () => never) {
  const asked = { files: 0, looks: [] as string[], steps: [] as { x: number; y: number; dt: number; fresh: boolean }[], laid: 0, gone: 0 };
  const given = {
    mirrorAt: () => null,
    laidGround: (terrain: (x: number, z: number) => number | null) => { asked.laid++; return (x: number, z: number, y: number) => (terrain(x, z) ?? y) + 0.05; },
    loadLook: async (name: string) => { asked.looks.push(name); return name === 'look:made-up' ? { make: make ?? ((_: number, options: { ground: (x: number, z: number, y: number) => number }) => {
      const object = new THREE.Object3D();
      return { object, size: 1, ready: Promise.resolve(), dispose: () => { asked.gone++; },
        step: (s: MovedState & { fresh?: boolean }, dt: number) => { asked.steps.push({ x: s.x, y: options.ground(s.x / 1000, s.z / 1000, s.y / 1000), dt, fresh: !!s.fresh }); } };
    }) } : null; },
  } as unknown as Page;
  return { asked, load: async () => { asked.files++; return given; } };
}
const scenery = (): Scenery & { shadowRevision: number } => {
  const s = { shadowRevision: 1, groundAt: () => 1.5, readGround: (read: (terrain: () => number, model: never) => unknown) => read(s.groundAt, {} as never) };
  return s as unknown as Scenery & { shadowRevision: number };
};

test('#10179: a page whose world moves nothing itself fetches and draws nothing', async () => {
  const { asked, load } = page(), drawn = new WorldMovedBodies(load);
  for (let t = 0; t < 5; t++) drawn.update([], t * 16, { camera: camera(), scenery: scenery() }, t * 16);
  await soon();
  assert.deepEqual([asked.files, asked.looks.length, asked.laid, drawn.group.children.length], [0, 0, 0, 0]);
});

test('#10179: a body stands in plain until its look is there, then is stepped on the ground as it is drawn', async () => {
  const { asked, load } = page(), drawn = new WorldMovedBodies(load), see = { camera: camera(), scenery: scenery() };
  drawn.update([body(), body({ id: 'b', look: null })], 1000, see, 0);
  const [a, b] = drawn.group.children, stand = a.children[0];
  assert.deepEqual([stand.children.length, stand.position.toArray()], [2, [1.25, 1.5, 2]], 'on the terrain at first');
  assert.ok(Math.abs(stand.rotation.y - Math.PI / 2) < 1e-9);
  await soon();
  assert.equal(a.children.length, 1, 'its look in place of the plain one');
  drawn.update([body(), body({ id: 'b', look: null })], 1016, see, 16);
  drawn.update([body(), body({ id: 'b', look: null })], 1032, see, 32);
  assert.deepEqual(asked.steps, [{ x: 1254, y: 1.55, dt: 0.016, fresh: true }, { x: 1258, y: 1.55, dt: 0.016, fresh: false }]);
  assert.equal(b.children[0].position.y, 1.55, 'the plain one stands on it too');
  drawn.update([body()], 60_000, see, 48);
  assert.deepEqual([asked.steps.at(-1)!.dt, asked.steps.at(-1)!.fresh], [0, true], 'the page looks at another time');
  assert.equal(drawn.group.children.length, 1, 'one that is gone is gone from the scene');
  assert.deepEqual([asked.files, asked.laid], [1, 1]);
  drawn.dispose();
  assert.deepEqual([asked.gone, drawn.group.children.length], [1, 0]);
});

test('#10179: what is laid on the ground is read again when the scenery changed, not in each frame', async () => {
  const { asked, load } = page(), drawn = new WorldMovedBodies(load), s = scenery(), see = { camera: camera(), scenery: s };
  drawn.update([body()], 0, see, 0);
  await soon();
  for (let now = 16; now < 6_000; now += 16) { if (now < 3_000) s.shadowRevision++; drawn.update([body()], now, see, now); }
  assert.equal(asked.laid, 3);
});

test('#10179: a look that fails, and one this page does not know, leave the plain body', async () => {
  const said = console.warn; let warned = 0; console.warn = () => { warned++; };
  try {
    const { load } = page(() => { throw new Error('made to fail'); }), drawn = new WorldMovedBodies(load), see = { camera: camera(), scenery: null };
    const all = [body(), body({ id: 'b', look: 'look:not-here' })];
    drawn.update(all, 0, see, 0);
    await soon();
    drawn.update(all, 16, see, 16);
    assert.deepEqual(drawn.group.children.map((r) => r.children[0].children.length), [2, 2]);
    assert.equal(warned, 1);
  } finally { console.warn = said; }
});

test('#10179: a look that did not load is asked for again later, for all its bodies at once', async () => {
  const said = console.warn; let warned = 0; console.warn = () => { warned++; };
  try {
    const { asked, load } = page(), see = { camera: camera(), scenery: null }, all = [body(), body({ id: 'b' })];
    let tries = 0;
    // the page's own file fails first, then the look's
    const drawn = new WorldMovedBodies(async () => { if (++tries === 1) throw new Error('offline'); const p = await load(); return tries === 2 ? { ...p, loadLook: async () => { throw new Error('offline'); } } as unknown as Page : p; });
    const go = async (now: number) => { drawn.update(all, now, see, now); await soon(); return drawn.group.children.map((r) => r.children[0].children.length); };
    assert.deepEqual(await go(0), [2, 2], 'plain');
    for (const now of [16, 5_000, 29_000]) await go(now);
    assert.deepEqual([tries, warned], [1, 1], 'not in each frame');
    await go(30_100); assert.deepEqual([tries, warned], [2, 2], 'half a minute later');
    await go(60_200); await go(60_300);
    assert.deepEqual([tries, warned, asked.looks], [2, 3, []], 'the file that came is kept; its look failed again');
  } finally { console.warn = said; }
});

test('#10179: the ground is read only under what is in the picture', () => {
  let read = 0;
  const { load } = page(), drawn = new WorldMovedBodies(load), s = { ...scenery(), groundAt: () => { read++; return 0; } } as unknown as Scenery;
  const far = body({ id: 'far', look: null, at: (t) => ({ ...at(t), x: 400_000 }) }), behind = body({ id: 'behind', look: null, at: (t) => ({ ...at(t), z: 60_000 }) });
  drawn.update([far, behind], 0, { camera: camera(), scenery: s }, 0);
  const frame = (bodies: MovedBody[], t: number) => { read = 0; drawn.update(bodies, t, { camera: camera(), scenery: s }, t); return read; };
  assert.deepEqual([read, drawn.group.children.map((r) => r.visible)], [1, [false, false]], 'the one behind, not the far one');
  assert.equal(frame([far, behind], 16), 0);
  assert.equal(frame([body({ look: null }), far, behind], 32), 2, 'come new: once to know where it is, once to draw it');
  assert.equal(frame([body({ look: null }), far, behind], 48), 1);
  assert.equal(frame([far, behind], 2100), 1);
});

test('#10179: on a floor of its own a body and its feet stand at the floor\'s height, on the open ground at the drawn one', async () => {
  const { asked, load } = page(), drawn = new WorldMovedBodies(load), see = { camera: camera(), scenery: scenery() };
  const on = (y: number, floor?: boolean) => [null, 'look:made-up'].map((look, i) => body({ id: 'ab'[i], look, floor, at: (t) => ({ ...at(t), y }) }));
  let t = 1000;
  const heights = (y: number, floor?: boolean) => {
    drawn.update(on(y, floor), t += 16, see, t);
    return [drawn.group.children[0].children[0].position.y, asked.steps.at(-1)?.y, asked.steps.at(-1)?.fresh];
  };
  heights(3000, true); await soon();
  assert.deepEqual(heights(3000, true), [3, 3, true], 'upstairs, over the terrain');
  assert.deepEqual(heights(3000, true), [3, 3, false]);
  assert.deepEqual(heights(-2260, true), [-2.26, -2.26, false], 'in a hall sunk into the ground');
  assert.deepEqual(heights(1480), [1.55, 1.55, true], 'put out of doors while it is drawn: what is laid on the terrain, and its feet anew');
  assert.deepEqual(heights(500, true), [0.5, 0.5, true], 'and in again, on a deck');
});

test('#10179: a body mirrors the scene where no space has a picture of its own', () => assert.equal(mirrorAt(0, 0, 0), null));

test('#10178: a walk the world has metres over the drawn ground is in the picture where it is drawn', () => {
  const drawn = new WorldMovedBodies(page().load), flat = { ...scenery(), groundAt: (x: number) => x < 50 ? -2.2 : 0 } as Scenery, c = camera();
  const above = (x: number, y: number) => { c.position.set(x, y + 1.5, 5); c.lookAt(x, y - 1.5, 2); c.updateMatrixWorld(); };
  const seen = (x: number, y: number, t: number, now: number) => {
    drawn.update([body({ look: null, at: (t) => ({ ...at(t), x: x * 1000, y }) })], t, { camera: c, scenery: flat }, now);
    return [drawn.group.children[0].visible, drawn.group.children[0].children[0].position.y];
  };
  above(1, -2.2); // close, from above: 2.2 m over it is out of the picture
  assert.deepEqual(seen(1, 15, 0, 0), [true, -2.2]);
  above(101, 0); // where both agree
  assert.deepEqual(seen(101, 0, 60_000, 2100), [true, 0]);
  above(1, -2.2); // the picture's time jumps back: how far off it is drawn is read at once
  assert.deepEqual(seen(1, 15, 0, 2116), [true, -2.2]);
  drawn.dispose();
});

test('#10178: one without a walk stands on the hill it was put into, and stays up on what it was put on', () => {
  const drawn = new WorldMovedBodies(page().load), hill = { ...scenery(), groundAt: () => 40 } as Scenery, here = (y: number, more: Partial<MovedBody>) => body({ look: null, at: (t) => ({ ...at(t), y, speed: 0, doing: 'stands' }), ...more });
  const c = camera(); c.position.set(1, 41, 8); c.lookAt(1, 40, 2); c.updateMatrixWorld();
  const y = (b: MovedBody) => { drawn.update([b], 1000, { camera: c, scenery: hill }, 0); const { visible, children } = drawn.group.children[0]; return visible && children[0].position.y; };
  assert.equal(y(here(0, { placed: true })), 40, 'forty metres under the ground by its height: on it, and in the picture');
  assert.equal(y(here(40_900, { placed: true })), 40.9, 'on a table');
  assert.equal(y(here(40_200, { placed: true })), 40, 'a little over the ground: on it');
  assert.equal(y(here(40_900, {})), 40, 'with a walk again: on the ground');
  drawn.dispose();
});
