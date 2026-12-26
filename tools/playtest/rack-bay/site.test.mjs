import assert from 'node:assert/strict';
import test from 'node:test';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { setupParts } from './build-setup.mjs';
import { readPlan } from './v1-build-plan.mjs';
import { foremanPoint, openRequest, placeSite, rehearse, siteOps, siteScene, stations } from './site.mjs';

const plan = 'mars:rack_bay';
const ground = 'ground';
const at = Object.freeze({ x: 4, z: 48.5 });
const row = (place, kind, at, yaw) => Object.freeze({
  place,
  op: Object.freeze({ op: 'place', kind, at: Object.freeze(at), title: 'stock', ...(yaw === undefined ? {} : { yaw }) }),
});
const list = Object.freeze([
  row('upright_a', 'mars:rack_upright_12ft', [4.3, 0, 8.5], 90_000),
  row('beam_a', 'mars:deck_beam', [2, 0, 6.5]),
  row('upright_b', 'mars:rack_upright_12ft', [3, 0, 9.5], 0),
]);

test('one creator operation per call: plan first, translated stock in list order and yaw in millidegrees', () => {
  const ops = siteOps(list, { plan, ground, at });
  assert.deepEqual(ops, [
    { op: 'place', name: 1, kind: plan, in: ground, at: [4, 0, 48.5], title: 'joined build' },
    { ...list[0].op, in: ground, name: 1, at: [4.3, 0, 48.5] },
    { ...list[1].op, in: ground, name: 1, at: [2, 0, 46.5] },
    { ...list[2].op, in: ground, name: 1, at: [3, 0, 49.5] },
  ]);
  assert.deepEqual(siteOps(list, { plan, ground, at: { x: -2, z: 0 } }).map((op) => op.at), [
    [-2, 0, 0], [4.3 - 6, 0, 0], [-4, 0, -2], [-3, 0, 1],
  ]);
  assert.notStrictEqual(ops[1].at, list[0].op.at);
});

test('scene file uses the plan origin, scene names, and radians', () => {
  const footprint_m = Object.freeze([10, 12]);
  const scene = siteScene(list, Object.freeze({
    plan, name: 'yard', what: 'A build site.', about: 'A plan with its stock.', footprint_m,
  }));
  assert.deepEqual(JSON.parse(JSON.stringify(scene)), {
    schema: 'souls-scene/1',
    name: 'yard',
    what: 'A build site.',
    about: 'A plan with its stock.',
    footprint_m: [10, 12],
    ops: [
      { op: 'place', name: 'plan', kind: plan, in: 'spot', at: [0, 0, 0], title: 'joined build' },
      { ...list[0].op, name: 'part-1', in: 'spot', at: [4.3 - 4, 0, 0], yaw: Math.PI / 2 },
      { ...list[1].op, name: 'part-2', in: 'spot', at: [-2, 0, -2] },
      { ...list[2].op, name: 'part-3', in: 'spot', at: [-1, 0, 1], yaw: 0 },
    ],
  });
  assert.notStrictEqual(scene.footprint_m, footprint_m);
  assert.notStrictEqual(scene.ops[1].at, list[0].op.at);
});

test('builder stations and foreman point are relative to the plan', () => {
  assert.deepEqual(stations({ x: 0, z: 0 }), [
    [-3, 0, -5], [-3.5, 0, -4.134], [-4.5, 0, -4.134], [-5, 0, -5],
  ]);
  assert.deepEqual(stations({ x: 10, z: -2 }), [
    [7, 0, -7], [6.5, 0, -6.134], [5.5, 0, -6.134], [5, 0, -7],
  ]);
  assert.deepEqual(foremanPoint(at), [-6, 0, 34]);
});

test('the open request uses the exact act shape and the Soul client id', () => {
  const scope = '0123456789abcdef0123456789abcdef';
  const kind = 'mars:carry_activity@aabbccdd';
  const request = { op: 'act', verb: 'activity:propose', target: `${scope}-12`, params: { 1: kind } };
  assert.deepEqual(openRequest(`${scope}.12`, kind), request);
  assert.deepEqual(openRequest(`${scope}-12`, kind), request);
});

const deck = 'mars:deck_single';
const shade = 'mars:shade_site';
const activityKind = `mars:carry_activity@1220${'a'.repeat(64)}`, apartKind = `mars:take_apart_activity@1220${'b'.repeat(64)}`;
const id = n => `0123456789abcdef0123456789abcdef-${n}`;
const hash = text => createHash('sha256').update(text).digest('hex');

async function inScratch(t) {
  const root = join(REPO_ROOT, '.local');
  await mkdir(root, { recursive: true });
  const dir = await mkdtemp(join(root, 'rack-site-test-'));
  t.after(() => rm(dir, { force: true, recursive: true }));
  return dir;
}

function fake(plan, { failure, pending = false } = {}) {
  const list = setupParts(plan);
  const { slots } = readPlan(plan);
  const names = Object.keys(slots);
  const planId = id(100);
  const built = id(120), apart = id(121);
  const stock = Object.fromEntries(list.map((r, i) => [r.place, id(101 + i)]));
  const things = Object.fromEntries([...list.map((_, i) => [`part-${i + 1}`, id(101 + i)]).reverse(), ['plan', planId]]);
  const calls = [], bodies = new Map();
  // `apart`: the take-down is open, and four more joins bring every part back to where it lay.
  let joins = 0, opened = false, down = false, placed = false;
  const snapshot = () => [
    { id: id(1), kind: 'eden:ground@abcd' },
    { id: planId, kind: `${plan}@abcd`, parent: id(1) },
    ...list.map((r, i) => {
      const stands = joins >= 4 && joins < 8 || (failure?.keeps === r.place && joins === 8);
      return { id: stock[r.place], kind: `${r.op.kind}@abcd`, parent: stands ? planId : id(1), at: [i + (joins === 8 ? 0.25 : 0), 0, 0],
        ...(stands ? { slot: names.indexOf(r.place) + 1 } : {}) };
    }),
    ...(opened ? [{ id: built, kind: 'mars:carry_activity', parent: planId }] : []),
    ...(down ? [{ id: apart, kind: 'mars:take_apart_activity', parent: planId }] : []),
    ...bodies.values(),
  ];
  const god = async (verb, ...args) => {
    calls.push([verb, ...args]);
    if (verb === 'scene') {
      assert.deepEqual(args.slice(2), ['--at', failure?.at ?? '4,8.5']);
      const scene = JSON.parse(await readFile(args[1], 'utf8'));
          assert.deepEqual(scene.ops[0].at, [0, 0, 0]);
      assert.deepEqual(scene.footprint_m, plan === deck ? [18, 14] : [4, 6]);
      assert.deepEqual(scene.ops.slice(1).map(op => op.title), list.map(row => row.op.title));
      if (failure?.scene) return { ok: false, code: failure.scene === true ? 'edit.overlaps-thing' : failure.scene,
        op: 1, detail: 'external.host.invalid 192.0.2.1 /example/private raw fixture string' };
      placed = true;
      return { ok: true, placed: Object.keys(things).length, things };
    }
    if (verb === 'describe') {
      assert.ok(placed);
      return { ok: true, kinds: { [failure?.pin ?? activityKind]: {}, [apartKind]: {} }, nodes: snapshot() };
    }
    assert.equal(verb, 'export');
    const nodes = snapshot().map(({ slot, ...node }) => ({ ...node, ...(slot ? { pose: { slot } } : {}) }));
    let count = 200;
    for (const [name, slot] of Object.entries(slots)) {
      const node = nodes.find(n => n.id === stock[name]);
      node.links = (slot.joins ?? []).map(({ to }) => ({ id: id(count++), type: 'mars:joint@abcd', ends: [stock[name], stock[to]] }));
    }
    if (failure?.joint) {
      const owner = nodes.find(n => n.links?.length);
      if (failure.joint === 'missing') owner.links.shift();
      else owner.links[0].ends[1] = id(999);
    }
    await writeFile(args[0], JSON.stringify({ nodes }));
    return { ok: true };
  };
  let closed = false;
  const harness = {
    async start() {
      calls.push(['start']);
      return { god, async addSeat(label) {
        calls.push(['pair', label]);
        if (failure?.pair === label) throw new Error('raw fixture string must not appear outside setup');
        const body = id(10 + bodies.size);
        bodies.set(label, { id: body, kind: 'souls:body@abcd', parent: id(1) });
        let acted = false, reads = 0, left = false, again = 0;
        return {
          body,
          async cli(verb, ...args) {
            calls.push([label, verb, ...args]);
            if (verb === 'walk') {
              const [x, z] = args[0].split(',').map(Number);
              bodies.get(label).at = [x, 0, z];
              return { ok: true };
            }
            if (verb === 'look') return { ok: true };
            if (verb === 'leave') {
              assert.deepEqual(args, [again ? apart : built]);
              if (failure?.leave === label) return { ok: false, code: 'daemon-not-answering' };
              if (again) again = 2;
              left = true;
              return { ok: true };
            }
            if (verb === 'events') {
              const since = args[0] === '--since' ? Number(args[1]) : 0;
              if (again) {
                const n = again === 2 && since >= 24 ? 26 : 24;
                return { ok: true, cursor: n, events: [{ n, kind: 'answer', sequence: n, answer: 1 }] };
              }
              if (left && since >= 12) return { ok: true, cursor: 14, events: [{ n: 14, kind: 'answer', sequence: 22, answer: 1 }] };
              if (!acted) return { ok: true, cursor: 10, events: [] };
              const done = !(pending && label === 'Ada' && reads++ === 0);
              return { ok: true, cursor: 12, events: [
                { n: 11, kind: 'answer', sequence: 20, answer: 3 },
                ...(done ? [{ n: 12, kind: 'answer', sequence: 20, answer: 4, reason: failure?.cancelled === label ? 'cancelled' : 'completed' }] : []),
                ...(failure?.extra === label ? [{ n: 13, kind: 'answer', sequence: 21, answer: 4 }] : []),
              ] };
            }
            if (acted) {
              again = 1;
              if (label === 'Foreman') {
                assert.deepEqual([verb, ...args], ['act', '--request-json', JSON.stringify(openRequest(planId, apartKind))]);
                down = true;
                return { ok: true };
              }
              assert.deepEqual([verb, ...args], ['join', apart]);
              joins++;
              return { ok: true, joined: apart };
            }
            acted = true;
            if (label === 'Foreman') {
              assert.deepEqual([verb, ...args], ['act', '--request-json',
                JSON.stringify(openRequest(planId, activityKind))]);
              opened = true;
              return { ok: true };
            }
            assert.deepEqual([verb, ...args], ['join', built]);
            if (failure?.join === label) return { ok: false, code: failure.code ?? 'role-taken' };
            joins++;
            return pending && label === 'Ada' ? { ok: true, pending: true } : { ok: true, joined: built };
          },
        };
      } };
    },
    async close() {
      closed = true;
      calls.push(['close']);
    },
  };
  return { list, slots, stock, god, harness, calls, get closed() { return closed; } };
}

test('the authoritative deck bytes and derived shade rows stay pinned', async () => {
  const deckFile = new URL('fixtures/single-bay-east-final-sheet.json', import.meta.url);
  assert.equal(hash(await readFile(deckFile)), 'e819b101f1643f745b58410aba02897f6fb96dfcf716209a58e871d4430df66e');
  assert.equal(hash(JSON.stringify(setupParts(shade))), 'ccc8ea58187530919ed6e2751af910fcca024b5ecc5b631f74039b5bbc9f16ae');
});

test('site B and shade map reordered scene results to list labels, without moving the plan origin', async t => {
  const dir = await inScratch(t);
  for (const [plan, at] of [[deck, { x: 4, z: 48.5 }], [shade, { x: -36, z: 8.5 }]]) {
    const world = fake(plan, { failure: { at: `${at.x},${at.z}` } });
    const site = await placeSite({ dir, plan, at, god: world.god, list: world.list });
    assert.deepEqual(site, {
      planId: id(100), stock: world.stock, open: openRequest(id(100), activityKind),
      foreman: foremanPoint(at), stations: stations(at),
    });
    assert.deepEqual(world.calls.map(([verb]) => verb), ['scene', 'describe']);
  }
});

test('rehearsal verifies the five controller acts, slot ids and joints on each plan', async t => {
  const dir = await inScratch(t);
  for (const [plan, count, joints] of [[deck, 13, 24], [shade, 5, 6]]) {
    const world = fake(plan, { pending: true });
    const leaves = () => world.calls.filter(([, verb]) => verb === 'leave').length;
    let atBuilt, atLeft;  // #6499: a film keeps running after the last leave, on a world that still runs
    const result = await rehearse({ dir, plan, list: world.list, harness: world.harness, buildMs: 3000,
      onBuilt: () => { atBuilt = leaves(); }, onLeft: () => { atLeft = [world.closed, leaves()]; } });
    assert.deepEqual([atBuilt, atLeft], [0, [false, 4]]);
    assert.deepEqual([result.ok, result.placed, result.joints, result.acts, result.left], [true, count, joints, 5, 4], JSON.stringify(result));
    assert.deepEqual([result.refusals, result.clientErrors], [{}, {}]);
    for (const verb of ['look', 'leave']) {
      assert.deepEqual(world.calls.filter(([, v]) => v === verb).map(([label]) => label), ['Ada', 'Bo', 'Cy', 'Di'], verb);
    }
    assert.ok(world.closed);
    assert.equal(world.calls.filter(([, verb]) => verb === 'join').length, 4);
    assert.equal(world.calls.filter(([, verb]) => verb === 'act').length, 1);
  }
});

test('#7794: the same five take it down again, one join each, and every part lies near where it lay', async t => {
  const dir = await inScratch(t);
  const world = fake(deck), order = [];
  const result = await rehearse({ dir, plan: deck, list: world.list, harness: world.harness, buildMs: 5000, takeDown: true,
    onLeft: () => order.push('left'), onTakeDown: () => order.push('opens'), onDown: () => order.push('down') });
  assert.equal(result.ok, true, JSON.stringify(result));
  assert.deepEqual(order, ['left', 'opens', 'down']);
  assert.deepEqual([result.down.parts, result.down.acts, result.down.left], [13, 5, 4]);
  assert.ok(Object.values(result.down.back).every(({ mm }) => mm === 250));
  for (const verb of ['look', 'join', 'leave']) assert.equal(world.calls.filter(([, v]) => v === verb).length, 8, verb);
  const kept = fake(deck, { failure: { keeps: 'frame_2' } });
  const stopped = await rehearse({ dir, plan: deck, list: kept.list, harness: kept.harness, buildMs: 1500, takeDown: true });
  assert.deepEqual([stopped.ok, stopped.failed.step, stopped.failed.code, stopped.failed.place, Object.keys(stopped.back).length],
    [false, 'take-down', 'stalled', 'frame_2', 12]);
});

test('scene, pairing, join, extra controller act and wrong-endpoint failures stop and clean up', async t => {
  const dir = await inScratch(t);
  for (const [failure, step, code, joins] of [
    [{ scene: true }, 'scene place', 'edit.overlaps-thing', 0],
    [{ scene: 'external.host.invalid' }, 'scene place', 'command-failed', 0],
    [{ pin: 'mars:carry_activity@external.host.invalid' }, 'describe', 'activity-kind-pin', 0],
    [{ pair: 'Bo' }, 'pair Bo', 'rehearsal-failed', 0],
    [{ join: 'Bo' }, 'join 2', 'role-taken', 2],
    [{ extra: 'Ada' }, 'join 1', 'extra-controller-intent', 1],
    [{ cancelled: 'Ada' }, 'join 1', 'cancelled', 1],
    [{ joint: 'wrong' }, 'joints', 'wrong-joint', 4],
    [{ joint: 'missing' }, 'joints', 'missing-joint', 4],
  ]) {
    const world = fake(deck, { failure, pending: Boolean(failure.cancelled) });
    const result = await rehearse({ dir, plan: deck, list: world.list, harness: world.harness });
    assert.equal(result.ok, false);
    assert.deepEqual([result.failed.step, result.failed.code], [step, code]);
    assert.equal(world.calls.filter(([, verb]) => verb === 'join').length, joins);
    assert.ok(world.closed);
    assert.doesNotMatch(JSON.stringify(result), /raw fixture string|external\.host\.invalid|192\.0\.2\.1|\/example\/private/);
    if (failure.joint) {
      assert.equal(result.failed.place, 'beam_1_low_l');
      assert.equal(result.failed.onePart, 'deck_kinds::member_beam::member_beam_after_joins');
    }
    if (failure.scene) {
      assert.equal(result.failed.place, world.list[0].place);
      assert.equal(world.calls.filter(([verb]) => verb === 'pair').length, 0);
    }
  }
});

test('#9120: refusals and client errors are counted by code; a daemon that does not answer a leave fails the run', async t => {
  const dir = await inScratch(t);
  for (const [failure, step, refusals, clientErrors] of [
    [{ join: 'Bo' }, 'join 2', { 'role-taken': 1 }, {}],
    [{ join: 'Bo', code: 'part.way-blocked' }, 'join 2', { 'part.way-blocked': 1 }, {}],
    [{ join: 'Bo', code: 'external.host.invalid' }, 'join 2', {}, { other: 1 }],
    [{ cancelled: 'Ada' }, 'join 1', { cancelled: 1 }, {}],
    [{ leave: 'Cy' }, 'leave 3', {}, { 'daemon-not-answering': 1 }],
  ]) {
    const world = fake(deck, { failure });
    const result = await rehearse({ dir, plan: deck, list: world.list, harness: world.harness });
    assert.deepEqual([result.ok, result.failed.step, result.refusals, result.clientErrors], [false, step, refusals, clientErrors]);
    assert.ok(world.closed);
  }
});

test('local pairing preserves explicit choices without selecting a new Soul by default', async t => {
  const { testOwner } = await import('./staged.mjs');
  const fetch = t.mock.method(globalThis, 'fetch', async () => ({ status: 200, json: async () => ({}) }));
  const { post } = testOwner('http://test.invalid', 'Local Tester');
  for (const body of [{ confirm: true }, { confirm: true, name: 'Chosen Soul' }]) await post('/v1/pair/approve', body);
  await post('/v1/account/view-token');
  assert.deepEqual(fetch.mock.calls.map(call => JSON.parse(call.arguments[1].body)), [
    { confirm: true, test_person: 'Local Tester' },
    { confirm: true, name: 'Chosen Soul', test_person: 'Local Tester' },
    { name: 'Local Tester', test_person: 'Local Tester' },
  ]);
});

test('an unrecognized stock field is rejected before any creator command', async t => {
  const dir = await inScratch(t);
  const world = fake(deck);
  world.list[0].op.repeat = { count: 2, row_m: 2 };
  await assert.rejects(placeSite({ dir, plan: deck, at, god: world.god, list: world.list }), { code: 'invalid-stock-row' });
  assert.deepEqual(world.calls, []);
});

test('list prints the plan\'s own site list, the file place and local take as --list (#8291)', async () => {
  const { execFileSync } = await import('node:child_process');
  const site = join(REPO_ROOT, 'tools/playtest/rack-bay/site.mjs');
  for (const kind of [deck, shade]) {
    assert.deepEqual(JSON.parse(execFileSync(process.execPath, [site, 'list', '--plan', kind], { encoding: 'utf8' })), setupParts(kind));
  }
  assert.throws(() => execFileSync(process.execPath, [site, 'list', '--plan', 'mars:no_such_plan'], { stdio: 'pipe' }), (e) => e.status === 1 && JSON.parse(e.stdout).failed.code === 'usage');
});
