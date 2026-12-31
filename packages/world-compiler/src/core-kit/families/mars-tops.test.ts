// #9806: nine pieces of Mars furniture have their top where it is drawn (that it is: tools/check/set-down/heights.test.mjs).
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { footprintToBaked } from '@souls/generators';
import { coreLibrary } from '../../library.ts';
import { WorldModel } from '../../model.ts';
import { MARS_TOPS } from './mars-tops.family.ts';

const root = new URL('../../../../../', import.meta.url);
const index = JSON.parse(readFileSync(new URL('worlds/core-assets/mars-tops.index.json', root), 'utf8')).assets;

test('each sidecar in the index is its file, and each is one kind\'s', () => {
  for (const [sha, a] of Object.entries<{ path: string; bytes: number; baked: unknown }>(index)) {
    const text = readFileSync(new URL(a.path, root), 'utf8');
    assert.equal(createHash('sha256').update(text).digest('hex'), sha, a.path);
    assert.equal(Buffer.byteLength(text), a.bytes, a.path);
    assert.deepEqual(a.baked, JSON.parse(JSON.stringify(footprintToBaked(JSON.parse(text)))), a.path);
  }
  assert.deepEqual(Object.keys(index).sort(), MARS_TOPS.map(([, , sha]) => sha).sort());
});

test('@3 is @2\'s mesh and size with one top, over the same sides but for the lip', () => {
  const library = coreLibrary(), m = new WorldModel({ constants: { ground: 'land' }, seed: 'tops', assets: (sha) => index[sha] });
  m.library = library;
  for (const [name, top] of MARS_TOPS) {
    const old = library.get(`core/mars-${name}@2`)!, next = library.get(`core/mars-${name}@3`)!;
    assert.deepEqual([(next.make as { asset: string }).asset, next.size], [(old.make as { asset: string }).asset, old.size], name);
    assert.ok(!('footprint' in old.make), `${name}@2 keeps its one box`);
    const boxes = m.bake(next, {}, 1).colliders, slot = next.slots[0];
    assert.ok(boxes.every((b) => b.y0 === 0 && b.y1 === top), `${name}: one level`);
    assert.deepEqual([slot.id, slot.p[1], slot.height, next.components.surface!.height], ['top', top, top, top], name);
    if (name === 'sink-counter-lip-2') continue;
    const x = boxes.flatMap((b) => [b.c[0] - b.half[0], b.c[0] + b.half[0]]), z = boxes.flatMap((b) => [b.c[1] - b.half[1], b.c[1] + b.half[1]]);
    const area = boxes.reduce((s, b) => s + 4 * b.half[0] * b.half[1], 0), [w, , l] = old.size!.box;
    for (const [is, was] of [[Math.max(...x), w / 2], [-Math.min(...x), w / 2], [Math.max(...z), l / 2], [-Math.min(...z), l / 2], [area, w * l]]) assert.ok(Math.abs(is - was) < 1e-3, `${name}: ${is}, was ${was}`);
  }
});
