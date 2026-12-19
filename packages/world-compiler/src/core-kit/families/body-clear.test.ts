// #8883: the body-clear building revision is pinned; a change here is a new revision.
import test from 'node:test';
import assert from 'node:assert/strict';
import { coreLibrary } from '../../library.ts';
import { BODY_CLEAR } from './body-clear.family.ts';

const PINNED: [string, string, string][] = [
  ['core/cottage@4', 'core/cottage@5', '6cf474c552e67628f2f93921dc6c4291372688bdde3e3b2551de45b3a6cef442'],
];
type Made = { make: { args: Record<string, unknown> } };
const bare = (d: unknown) => { const { bodyClear: _, ...args } = (d as Made).make.args; return JSON.stringify({ ...(d as object), version: 0, ref: 0, hash: 0, description: 0, make: { ...(d as Made).make, args } }); };

test('body-clear revisions: pinned bytes, room for a medium body on the way up, nothing else changed', () => {
  const library = coreLibrary();
  for (const [from, ref, hash] of PINNED) {
    const old = library.get(from)!, d = library.get(ref)!;
    assert.equal(d.hash, hash, `${ref} keeps its bytes`);
    assert.equal((d as unknown as Made).make.args.bodyClear, BODY_CLEAR);
    assert.equal((old as unknown as Made).make.args.bodyClear, undefined, `${from} has none`);
    assert.equal(bare(d), bare(old), `${ref} is ${from} apart from the room it leaves`);
  }
});
