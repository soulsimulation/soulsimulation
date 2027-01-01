import assert from 'node:assert/strict';
import test from 'node:test';
import { LINK_NOTES, endLinkNote, linkNote, linkPlace, linkTimeVerdict, onLinkNote, pointPose, sayLinkNote } from './place-link.ts';
import { TICK_US } from '../v2-engine/takes.ts';
import { Terrain } from '@souls/ground';
import { WorldModel } from '@souls/world-compiler';
import { WorldEntityLayer } from '../world/WorldEntityLayer.ts';
import { SheetGround } from '../v2-engine/source/sheet-ground.ts';
import { fixTerrain } from '../v2-engine/source/scene-offer.ts';
import { streamSnapshot } from '../v2-engine/source/stream-scene.ts';
import type { NodeRec } from '../v2-engine/source/source.ts';

test('L1: ?at=<x>,<z> names a point, ?place= a place; ?at= with &eye= stays the shot camera', () => {
  assert.deepEqual(linkPlace('?at=12.5,-40'), { at: [12.5, -40] });
  assert.deepEqual(linkPlace('?at=1,2,3'), { at: [1, 3] });
  assert.deepEqual(linkPlace('?place=p_square'), { place: 'p_square' });
  assert.equal(linkPlace('?at=1,2,3&eye=4,5,6'), null);
  assert.equal(linkPlace(''), null);
  // L3: a point the page cannot read is a bad link, said once
  for (const s of ['?at=', '?at=abc', '?at=1', '?at=1,,2', '?at=1,2,3,4']) assert.deepEqual(linkPlace(s), { bad: LINK_NOTES.offMap }, s);
  assert.deepEqual(linkPlace('?place=%20'), { bad: LINK_NOTES.unknownPlace });
});

test('L1/L3: the camera looks at a point on the map from above and behind; off the map, no pose', () => {
  const pose = pointPose(10, -20, 3, 400)!;
  assert.deepEqual(pose.target, [10, 3, -20]);
  assert.ok(pose.eye[1] > 3 && pose.eye[2] > -20);
  assert.equal(pointPose(201, 0, null, 400), null);
  assert.deepEqual(pointPose(5, 5, null, null)!.target, [5, 0, 5]);
});

/** What a link to (x, z) opens on, asked of the layer as the page asks it, once the stream told it this ground. */
function linked(ground: object | null) {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const layer = new WorldEntityLayer((p) => p);
  if (ground) {
    const snap = streamSnapshot([{ id: 'g', kind: 'content:ground@1', parent: null, ...ground } as unknown as NodeRec], 'w', undefined, undefined, 'far' in ground ? new SheetGround() : null);
    const model = new WorldModel({ constants: { ground: 'land', extent: snap.constants.extent }, seed: 'link' });
    model.terrain = new Terrain(snap.ground); fixTerrain(model.terrain, snap.heights); Object.assign(layer, { model });
  }
  return (x: number, z: number) => pointPose(x, z, layer.groundAt(x, z), layer.worldExtent());
}

test('a world that lies to one side of 0, 0: a place in it opens, though none of its heights is here yet', () => {
  const at = linked({ far: [{ x: 0, z: 0, hash: 'h', bytes: 1 }], farBox: [-2176, -512, 800, 2048] });
  assert.deepEqual(at(-1549, 927)!.target, [-1549, 0, 927]);
  assert.deepEqual(at(-2170, 1990)!.target, [-2170, 0, 1990]);
  assert.equal(at(1400, 0), null, 'half as wide as the world, and off it');
  assert.equal(at(0, -600), null);
});

test('no place is off a world that is not read yet; one without a ground of its own has the level land the page draws', () => {
  assert.deepEqual(linked(null)(-1549, 927)!.target, [-1549, 0, 927]);
  const level = linked({});
  assert.deepEqual(level(400, -400)!.target, [400, 0, -400]);
  assert.equal(level(5000, 0), null);
});

test('L2/L3: a time is sought where it is kept; one not kept or not reached opens live', () => {
  const hour = 3600e6 / TICK_US, now = 100 * hour;
  // an old world keeps its last hour
  assert.equal(linkTimeVerdict(now - hour / 2, now, 0, false, hour), 'seek');
  assert.equal(linkTimeVerdict(now - 2 * hour, now, 0, false, hour), 'unavailable');
  assert.equal(linkTimeVerdict(now + hour, now, 0, false, hour), 'future');
  // a moved world keeps everything; a real-time world's future is past the wall clock
  const wallUs = Date.UTC(2026, 11, 2) * 1000, wallTick = wallUs / TICK_US;
  assert.equal(linkTimeVerdict(wallTick - 1000 * hour, wallTick - hour, wallUs, true, 0), 'seek');
  assert.equal(linkTimeVerdict(wallTick - 10, wallTick - hour, wallUs, true, 0), 'seek');
  assert.equal(linkTimeVerdict(wallTick + hour, wallTick, wallUs, true, 0), 'future');
});

test('#12168: a note goes once it is no longer so, and never another one', () => {
  const heard: (string | null)[] = [], off = onLinkNote((n) => heard.push(n));
  sayLinkNote('not yet'); endLinkNote(LINK_NOTES.noHistory); endLinkNote('not yet'); endLinkNote('not yet');
  off();
  assert.deepEqual(heard, ['not yet', null]);
  assert.equal(linkNote(), null);
});

test('L2/L3: each note is said once', () => {
  const heard: (string | null)[] = [];
  const off = onLinkNote((n) => heard.push(n));
  sayLinkNote(LINK_NOTES.future); sayLinkNote(LINK_NOTES.future);
  off();
  assert.deepEqual(heard, [LINK_NOTES.future]);
  assert.equal(linkNote(), LINK_NOTES.future);
});
