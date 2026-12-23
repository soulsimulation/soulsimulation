// #8883: the stair-clear building revision is pinned; a change here is a new revision.
import test from 'node:test';
import assert from 'node:assert/strict';
import { coreLibrary } from '../../library.ts';
import { STAIR_CLEAR_ARGS } from './stair-clear.family.ts';

const PINNED: [string, string, string][] = [
  ['core/cottage@4', 'core/cottage@5', 'b5af7c02186b6f47de1f58b130d6a8a0bf9dae76bc26819b5427c7e3b072bf91'],
];
type Made = { make: { args: Record<string, unknown> } };
const bare = (d: unknown) => { const { corridor: _c, frontRoom: _f, stairClear: _s, ...args } = (d as Made).make.args; return JSON.stringify({ ...(d as object), version: 0, ref: 0, hash: 0, description: 0, make: { ...(d as Made).make, args } }); };

test('stair-clear revisions: pinned bytes, room for a medium body upstairs, nothing else changed', () => {
  const library = coreLibrary();
  for (const [from, ref, hash] of PINNED) {
    const old = library.get(from)!, d = library.get(ref)!;
    assert.equal(d.hash, hash, `${ref} keeps its bytes`);
    for (const [k, v] of Object.entries(STAIR_CLEAR_ARGS)) {
      assert.equal((d as unknown as Made).make.args[k], v);
      assert.equal((old as unknown as Made).make.args[k], undefined, `${from} has no ${k}`);
    }
    assert.equal(bare(d), bare(old), `${ref} is ${from} apart from that room`);
  }
});
