// #9447: both revisions of the bridge are pinned, their bytes and the deck they make; a change here is a new revision.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { GENERATORS } from '@souls/generators';
import { coreLibrary } from '../../library.ts';
import { END_PLANK } from './bridge-ends.family.ts';

type Made = { hash: string; make: { args?: Record<string, unknown> } };
const PINNED: [string, string, string][] = [
  ['core/bridge@1', '7f682d090bf3f5e90146e298b557b76d6c279246cb51ebffd8a9b740bd96e3f7', '9a5a836feb11acb8effc2a24902dbdbaf47e5c6e41612e9cfe27e1300d42e728'],
  ['core/bridge@2', 'b7a1cb414363703ba81b17ce13754c40e74b184d9a0abda06f300a5f576e631b', 'a7927c1ff94740bd16e78a7664ff26d7224a9abb101288c8450a4c3d1ca561c3'],
];
/** Eden's four bridges, as they are placed. */
const PLACED: [[number, number][], Record<string, unknown>][] = [
  [[[129, 2], [144, 2]], { width: 3.2, material: 'stone', deck: 0.15, arch: 0.4, rails: true }],
  [[[129, 29], [144, 29]], { width: 3.2, material: 'stone', deck: 0.15, arch: 0.4, rails: true }],
  [[[-252, -61], [-225, -55]], { width: 4.2, material: 'stone', deck: 0.15, arch: 0.6, rails: true }],
  [[[-82, -152], [-58, -152]], { width: 1.8, material: 'wood', deck: 0.15, arch: 0.7, rails: true }],
];

test('bridge revisions: @1 keeps its bytes and its deck, @2 is @1 with deeper end planks', () => {
  const library = coreLibrary();
  for (const [ref, hash, deck] of PINNED) {
    const d = library.get(ref)! as unknown as Made;
    assert.equal(d.hash, hash, `${ref} keeps its bytes`);
    const made = PLACED.map(([path, params]) => GENERATORS['bridge/1'].physics({ params: params as never, args: d.make.args ?? {}, seed: 0, shape: { path } }));
    assert.equal(createHash('sha256').update(JSON.stringify(made)).digest('hex'), deck, `${ref} makes the deck it made`);
  }
  const [one, two] = PINNED.map(([ref]) => library.get(ref)! as unknown as Made);
  const bare = (d: Made) => { const { endPlank: _e, ...args } = d.make.args ?? {}; return JSON.stringify({ ...d, version: 0, ref: 0, hash: 0, description: 0, make: { ...d.make, args } }); };
  assert.equal(two.make.args?.endPlank, END_PLANK);
  assert.equal(bare(two), bare(one), '@2 is @1 apart from that depth');
});
