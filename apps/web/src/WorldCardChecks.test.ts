import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { CARD_CHECKS, CardChecks } from './WorldCardChecks.ts';
import { WorldRenderedVisibility } from './WorldRenderedVisibility.ts';
import type { RaysBy } from './WorldVisibilityInstances.ts';

/** Triangles the rays try while `run` runs. */
const tried = (run: () => void) => { const stock = THREE.Ray.prototype.intersectTriangle; let n = 0; THREE.Ray.prototype.intersectTriangle = function (...a) { n++; return stock.apply(this, a); }; try { run(); } finally { THREE.Ray.prototype.intersectTriangle = stock; } return n; };
/** A wall of many triangles across the view at z = 0, x from -40 to 40, with a gap from 0 to 10; drawn as a level of detail
 *  that answers rays through the file it stands for. */
function wall(material: THREE.Material = new THREE.MeshStandardMaterial({ side: THREE.DoubleSide }), quick = true) {
  const file = [new THREE.PlaneGeometry(40, 20, 200, 100).translate(-20, 0, 0), new THREE.PlaneGeometry(30, 20, 150, 100).translate(25, 0, 0)].map((g) => { g.computeBoundingSphere(); return new THREE.Mesh(g, material); });
  const level = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), material), answers: RaysBy = () => file;
  level.raycast = (ray, hits) => { const from = hits.length; for (const m of file) m.raycast(ray, hits); for (let i = from; i < hits.length; i++) hits[i].object = level; };
  if (quick) level.userData.raysBy = answers; return level;
}
type Card = { occluded: boolean; checkedAt: number; p: number[] };
function world(mesh: THREE.Object3D, count = 8) {
  const scene = new THREE.Scene(); scene.add(mesh); scene.updateMatrixWorld(true);
  const sight = new WorldRenderedVisibility(), checks = new CardChecks<Card>(sight), cards: Card[] = Array.from({ length: count }, (_, i) => ({ occluded: false, checkedAt: 0, p: [i * 5 - 17, 0, -10] }));   // the eye is far off: those at x 3 and 8 are seen through the gap
  let now = 1000; const picture = (dt = 16) => { now += dt; checks.frame(now, () => [...cards], () => [scene], () => ({ position: [0, 1, 400], target: [0, 0, 0], fov: 45 }), (c) => c.p); };
  return { scene, checks, cards, picture, sight };
}
const hidden = (cards: readonly Card[]) => cards.map((c) => c.occluded);
const RIGHT = [true, true, true, true, false, false, true, true];

test('a round tells who is hidden, a few cards a picture, and rests until the next', () => {
  const { cards, picture, checks } = world(wall()); let pictures = 0; while (cards.some((c) => !c.checkedAt) && pictures < 40) { picture(); pictures++; }
  assert.deepEqual(hidden(cards), RIGHT); assert.ok(pictures > 1); const n = checks.stats.checks; for (let i = 0; i < 5; i++) picture(); assert.equal(checks.stats.checks, n);
  for (const c of cards) c.p[0] = 4; picture(CARD_CHECKS.roundMs); for (let i = 0; i < 20; i++) picture(); assert.deepEqual(hidden(cards), cards.map(() => false), 'and they come back');
});
test('triangles tried in one picture: a level of detail goes by the cells of its file, not by its triangles', (t) => {
  const all = (quick: boolean) => { const { scene, sight, cards } = world(wall(undefined, quick)); const ask = () => { sight.prepareFresh([scene]); return sight.evaluate(() => cards.map((c) => sight.seen({ position: [0, 1, 400], target: [0, 0, 0], fov: 45 }, ['soul'], { soul: { p: [c.p[0], c.p[1], c.p[2]], yaw: 0, points: [[c.p[0], c.p[1] + 1.1, c.p[2]], [c.p[0], c.p[1] + 1.8, c.p[2]]] } }) === 0)); }; ask(); let seen: boolean[] = []; const n = tried(() => { seen = ask(); }); assert.deepEqual(seen, RIGHT); return n; };
  const before = all(false), cells = all(true), { picture, cards } = world(wall()); for (let i = 0; i < 60; i++) picture(); for (const c of cards) c.p[0] += 0.5; picture(CARD_CHECKS.roundMs);
  let most = 0; for (let i = 0; i < 20; i++) most = Math.max(most, tried(() => picture()));
  t.diagnostic(`eight Souls behind a wall of 70,000 triangles, tried in one picture: ${before} before, ${cells} by the cells, at most ${most} spread`);
  assert.ok(before > 400_000); assert.ok(cells < before / 50); assert.ok(most < before / 50);
});
test('a card keeps what it was while a large model is made ready, then is told right', () => {
  const g = new THREE.PlaneGeometry(80, 20, 600, 300); g.computeBoundingSphere(); const { cards, picture, sight } = world(new THREE.Mesh(g, new THREE.MeshStandardMaterial({ side: THREE.DoubleSide })), 1);   // 360,000 triangles
  const real = sight.seenBy.bind(sight), answers: (number | null)[] = []; sight.seenBy = (_until, ...a) => { const v = real(0, ...a); answers.push(v); return v; };   // no time at all: a slice a picture
  for (let i = 0; i < 80 && !cards[0].checkedAt; i++) { assert.equal(cards[0].occluded, false); picture(); }
  assert.equal(cards[0].occluded, true); assert.ok(answers.length > 10); assert.ok(answers.slice(0, -1).every((v) => v === null)); assert.equal(answers.at(-1), 0);
});
test('glass hides nobody, also as a level of detail; a Soul that has gone holds nobody up', () => {
  const { cards, picture } = world(wall(new THREE.MeshStandardMaterial({ side: THREE.DoubleSide, transparent: true, opacity: 0.3 })));
  cards[0].p = null as unknown as number[]; for (let i = 0; i < 40; i++) picture(); assert.deepEqual(hidden(cards), cards.map(() => false)); assert.ok(cards.slice(1).every((c) => c.checkedAt > 0));
});
