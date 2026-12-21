// #9188: the stair-foot building revisions are pinned; a change here is a new revision.
import test from 'node:test';
import assert from 'node:assert/strict';
import { coreLibrary } from '../../library.ts';
import { STAIR_FOOT } from './stair-foot.family.ts';

const PINNED: [string, string, string][] = [
  ['core/house@4', 'core/house@5', '9bd4aeef8a4da46bddb84583af6822c3fb5edb05bec0ddf6059687fd3ae42161'],
  ['core/hall@4', 'core/hall@5', '6137d44f643737ec842bcaada7d5be2e064192f5d4077d26746dd458267afe6f'],
];
type Made = { make: { args: Record<string, unknown> } };
const bare = (d: unknown) => { const { stairFoot: _s, ...args } = (d as Made).make.args; return JSON.stringify({ ...(d as object), version: 0, ref: 0, hash: 0, description: 0, make: { ...(d as Made).make, args } }); };

test('stair-foot revisions: pinned bytes, more floor at the foot of the stair, nothing else changed', () => {
  const library = coreLibrary();
  for (const [from, ref, hash] of PINNED) {
    const old = library.get(from)!, d = library.get(ref)!;
    assert.equal(d.hash, hash, `${ref} keeps its bytes`);
    assert.equal((d as unknown as Made).make.args.stairFoot, STAIR_FOOT);
    assert.equal((old as unknown as Made).make.args.stairFoot, undefined, `${from} has no stairFoot`);
    assert.equal(bare(d), bare(old), `${ref} is ${from} apart from that floor`);
  }
});
