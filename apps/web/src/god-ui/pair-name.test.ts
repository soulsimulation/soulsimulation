import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { approvePair, keepNewName, nameAgainLine, nameRefusedLine } from './pair-name.ts';

test('first day (28 Nov): a name another Soul of the world has says so, not "not kept"', () => {
  assert.equal(nameRefusedLine('name-taken'), 'That name is taken in this world; its agent can choose another.');
  assert.equal(nameRefusedLine('name'), 'That is not a name this world takes; its agent can choose another.');
  assert.equal(nameRefusedLine(null), 'The name was not kept; its agent can set one.', 'unreachable or another refusal');
});

// #10314: the name goes to the directory within the approval, not in a request after it.
const SOUL = `soul-${'1a'.repeat(16)}-0`;
const fresh = { code: 'BCDF-GHJK', soul: null, former: null, name: null as string | null };
type Body = Record<string, unknown>;
/** A directory as `/v1/pair/approve`, `/v1/account/souls` and `…/souls/profile` answer; `old`: from before #7897, it
 *  passes the approval's name over. `named`: the Soul's name as it stands, `taken`: another Soul's. */
function directory({ old = false, taken = '', asked = null as string | null } = {}) {
  const d = { calls: [] as [string, Body][], named: null as string | null, approved: false, before: async (_path: string) => {},
    post: async (path: string, body: Body) => {
      d.calls.push([path, body]); await d.before(path);
      const answer = (status: number, v: unknown) => new Response(JSON.stringify(v), { status });
      const name = typeof body.name === 'string' ? body.name : null, clash = !!name && name.toLowerCase() === taken.toLowerCase();
      if (path === '/v1/pair/approve') {
        if (!old && clash) return answer(409, { refused: 'name-taken', device: null });
        d.approved = true; d.named ??= (old ? null : name) ?? asked;
        return answer(200, { approved: true, soul: SOUL });
      }
      if (path === '/v1/account/souls') return answer(200, { souls: [{ soul: SOUL, world: 'hamlet', name: d.named }] });
      if (path === '/v1/account/souls/profile') { if (clash) return answer(409, { refused: 'name-taken' }); d.named = name; return answer(200, { ok: true }); }
      return answer(404, {});
    } };
  return d;
}
const paths = (d: { calls: [string, Body][] }) => d.calls.map(([p]) => p);

test('a new Soul: its name is in the approval, and nothing is written after it', async () => {
  const d = directory({ asked: 'Rowan' }), request = { ...fresh, name: 'Rowan' };
  const r = await approvePair(d.post, request, '  Bea   Lind ');
  assert.deepEqual(d.calls, [['/v1/pair/approve', { code: 'BCDF-GHJK', confirm: true, name: 'Bea Lind' }]]);
  assert.equal(r.ok, true); assert.equal(d.named, 'Bea Lind', 'named by the time the approval is answered');
  assert.equal(await keepNewName(d.post, request, SOUL, 'Bea Lind'), null);
  assert.ok(!paths(d).includes('/v1/account/souls/profile'));
});

test('a new Soul with no name typed: the approval names none', async () => {
  const d = directory();
  await approvePair(d.post, fresh, '   ');
  assert.equal(await keepNewName(d.post, fresh, SOUL, '   '), null);
  assert.deepEqual(d.calls, [['/v1/pair/approve', { code: 'BCDF-GHJK', confirm: true }]]);
});

test('a Soul that exists, one brought over and a creator keep their names: no request carries one', async () => {
  for (const had of [{ soul: SOUL }, { former: 'a1b2' }, { soul: `creator-${'2b'.repeat(16)}-7` }]) {
    const d = directory(), request = { ...fresh, ...had }; d.named = 'Wren';
    await approvePair(d.post, request, 'Bea');
    assert.equal(await keepNewName(d.post, request, SOUL, 'Bea'), null);
    assert.deepEqual(d.calls, [['/v1/pair/approve', { code: 'BCDF-GHJK', confirm: true }]]);
    assert.equal(d.named, 'Wren');
  }
});

test('a refused name: nothing is approved, the card says why, and the same request takes another name', async () => {
  const d = directory({ taken: 'Wren' });
  const no = await approvePair(d.post, fresh, 'wren');
  assert.deepEqual([no.ok, no.status, no.body.refused, d.approved], [false, 409, 'name-taken', false]);
  assert.equal(nameAgainLine(no.body.refused, 'wren'), 'Another Soul in this world is called wren. Choose another, or clear it and its agent can choose one.');
  assert.match(String(nameAgainLine('name', 'x')), /^That is not a name this world takes\. /);
  for (const other of ['too-many', 'unknown-code', undefined]) assert.equal(nameAgainLine(other, 'wren'), null);
  assert.equal((await approvePair(d.post, fresh, 'Bea')).ok, true); assert.equal(d.named, 'Bea');
});

test('an older directory passes the name over: it is written after the approval, over none or the one the agent asked for', async () => {
  for (const asked of [null, 'Rowan']) {
    const d = directory({ old: true, asked }), request = { ...fresh, name: asked };
    assert.equal((await approvePair(d.post, request, 'Bea')).ok, true);
    assert.equal(d.named, asked);
    assert.equal(await keepNewName(d.post, request, SOUL, 'Bea'), null);
    assert.equal(d.named, 'Bea'); assert.deepEqual(d.calls.at(-1), ['/v1/account/souls/profile', { soul: SOUL, name: 'Bea' }]);
  }
  const d = directory({ old: true, taken: 'Bea' });
  await approvePair(d.post, fresh, 'Bea');
  assert.equal(await keepNewName(d.post, fresh, SOUL, 'Bea'), nameRefusedLine('name-taken'), 'a name it refuses then is said');
});

test('a directory that answers late: the agent never sees the Soul approved without its name', async () => {
  const d = directory(); let answer!: () => void;
  d.before = (path) => (path === '/v1/pair/approve' ? new Promise((r) => { answer = r; }) : Promise.resolve());
  const going = approvePair(d.post, fresh, 'Bea');
  await new Promise((r) => setImmediate(r));
  assert.deepEqual([d.approved, d.named], [false, null]);
  answer(); await going;
  assert.deepEqual([d.approved, d.named], [true, 'Bea']);
  // the list after it is late, too: a name given meanwhile stays, and a list that never comes writes nothing
  d.before = async (path) => { if (path === '/v1/account/souls') d.named = 'Ash'; };
  assert.equal(await keepNewName(d.post, fresh, SOUL, 'Bea'), null); assert.equal(d.named, 'Ash');
  d.before = async () => { throw Error('unreachable'); };
  assert.equal(await keepNewName(d.post, fresh, SOUL, 'Bea'), null);
  assert.ok(!paths(d).includes('/v1/account/souls/profile'));
});
