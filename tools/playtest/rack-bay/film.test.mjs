import assert from 'node:assert/strict';
import test from 'node:test';
import { CAMERA, buildSeen, cameraOf, followBuild, moveOf } from './film.mjs';
import { readPlan } from './v1-build-plan.mjs';

test('a camera is where it stands, what it looks at and its angle; anything else is refused', () => {
  assert.deepEqual(cameraOf('-5.4,2.8,14.4/3,1.5,7.6/37.5'), { position: [-5.4, 2.8, 14.4], target: [3, 1.5, 7.6], fov: 37.5 });
  assert.equal(moveOf(CAMERA).path.length, 3);
  for (const bad of ['1,2,3/4,5,6', '1,2/4,5,6/40', '1,2,x/4,5,6/40', '1,2,3/4,5,6/0']) assert.throws(() => cameraOf(bad), /a camera is/);
});

test('one camera stands still; several are one move, each at its second and in order', () => {
  assert.deepEqual(moveOf(['1,2,3/4,5,6/40']), { fixed: { position: [1, 2, 3], target: [4, 5, 6], fov: 40 } });
  assert.deepEqual(moveOf(['1,2,3/4,5,6/40@0', '1,2,4/4,5,6/38@20']).path.map(p => [p.at, p.fov]), [[0, 40], [20, 38]]);
  assert.throws(() => moveOf(['1,2,3/4,5,6/40@20', '1,2,4/4,5,6/38@20']), /in order/);
  assert.throws(() => moveOf(['1,2,3/4,5,6/40', '1,2,4/4,5,6/38@20']), /in order/);
});

test('the build is read from what everybody is shown: its members, the first part off the ground, the parts in place', () => {
  const nodes = new Map(), lay = new Map(), pos = [0, 0, 0];
  const put = n => nodes.set(n.id, { slot: null, pos, ...n }), seen = () => { const { open, members, lifted, placed } = buildSeen(nodes, 'mars:shade_site', lay); return [open, members, lifted, placed]; };
  const [first, second] = Object.values(readPlan('mars:shade_site').slots).map(slot => slot.kinds[0]);
  put({ id: 'a.1', kind: 'mars:ground' }); put({ id: 'a.2', kind: 'mars:shade_site@1220', parent: 'a.1' });
  put({ id: 'a.3', kind: `${first}@1220`, parent: 'a.1' }); put({ id: 'a.4', kind: `${second}@1220`, parent: 'a.1' });
  assert.deepEqual(seen(), [false, 0, false, 0]);
  put({ id: 'a.5', kind: 'mars:carry_activity@1220', parent: 'a.2' });
  // a member of something else is not one of this build
  put({ id: 'a.6', kind: 'souls:body', parent: 'a.1', links: [['souls:member', 'a.5']] }); put({ id: 'a.7', kind: 'souls:body', parent: 'a.1', links: [['souls:member', 'a.9']] });
  assert.deepEqual(seen(), [true, 1, false, 0]);
  put({ id: 'a.3', kind: `${first}@1220`, parent: 'a.1', pos: [0, 0, 500] });
  assert.deepEqual(seen(), [true, 1, true, 0]);
  put({ id: 'a.3', kind: `${first}@1220`, parent: 'a.2', slot: 1 });
  assert.deepEqual(seen(), [true, 1, true, 1]);
});

test('the film is over when the parts are placed and everybody has left; else it says why it stops', async () => {
  const run = async (rows, stillMs = 1000, stoppedMs = 1000) => {
    const told = []; let i = 0, t = 0;
    const look = () => { const [open, members, lifted, placed] = rows[Math.min(i, rows.length - 1)]; return { open, members, lifted, placed, parts: 2 }; };
    return [await followBuild({ look, stillMs, stoppedMs, tell: what => told.push(what), now: () => t, wait: async () => { i++; t += 400; } }), told];
  };
  assert.deepEqual(await run([[false, 0, false, 0], [true, 0, false, 0], [true, 2, false, 0], [true, 2, true, 0], [true, 2, true, 2], [true, 1, true, 2], [false, 0, true, 2]]),
    ['finished', ['opened', 'joined', 'first part lifted', 'placed', 'left', 'left']]);
  assert.equal((await run([[true, 3, false, 0], [true, 0, false, 0]]))[0], 'all-left');
  assert.equal((await run([[true, 3, true, 1]]))[0], 'still');
  // before the first lift a late builder is waited for; after it the crew does not stand still so long
  const late = [[true, 3, false, 0], [true, 3, false, 0], [true, 3, false, 0], [true, 3, false, 0], [true, 4, true, 2], [true, 0, true, 2]];
  assert.equal((await run(late, 9000, 1000))[0], 'finished');
  assert.equal((await run(late, 1000, 9000))[0], 'still');
  assert.equal((await run([[true, 0, false, 0]]))[0], 'nobody-came');
  assert.equal((await run([[false, 0, false, 0]]))[0], 'not-opened');
});
