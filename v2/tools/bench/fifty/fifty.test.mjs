// #8108: the fifty-Souls load's parts that need no world: the seeded plan (even, uneven, the party minute), the mind's
// reading of the client's answers, where the loads go, and the report's counts of what was unanswered, refused and stuck.
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { test } from 'node:test';
import { clearSpots, nameOf } from './fifty.mjs';
import { AWAY, PARTY, act, idsHere, joinHere, namesNear, plan } from './mind.mjs';
import { quantile, summary, table } from './report.mjs';

const ID = (n) => `${'ab'.repeat(16)}-${n}`;

test('the plan is fixed by its seed, and its two arms intend about as many turns, evenly or not', () => {
  const uneven = plan({ arm: 'uneven', n: 50, seconds: 600, seed: 's' }), even = plan({ arm: 'even', n: 50, seconds: 600, seed: 's' });
  assert.deepEqual(plan({ arm: 'uneven', n: 50, seconds: 600, seed: 's' }), uneven);
  assert.notDeepEqual(plan({ arm: 'uneven', n: 50, seconds: 600, seed: 't' }).souls, uneven.souls);
  assert.equal(createHash('sha256').update(JSON.stringify(uneven.souls)).digest('hex').slice(0, 16), '932649c363180810');
  assert.ok(Math.abs(even.summary.acts - uneven.summary.acts) < 0.15 * uneven.summary.acts, `${even.summary.acts} against ${uneven.summary.acts}`);
  assert.ok(uneven.summary.topTenthShare > 1.5 * even.summary.topTenthShare);
  assert.equal(uneven.souls.filter((s) => s.away).length, Math.round(AWAY.share * 50));
  assert.equal(even.souls.filter((s) => s.away || s.arrive > 0).length, 0);
});

test('in the party minute every Soul acts within ten seconds and half of them speak to a neighbour', () => {
  for (const arm of ['even', 'uneven']) {
    const p = plan({ arm, n: 50, seconds: 600, seed: 's' }), party = p.souls.map((s) => s.acts.filter((a) => a.party));
    assert.equal(p.partyAt, 600 - PARTY.lengthS);
    assert.ok(party.every((a) => a.length === 1 && a[0].at >= p.partyAt && a[0].at <= p.partyAt + PARTY.withinS));
    assert.equal(party.filter(([a]) => a.kind === 'say').length, 25);
  }
});

test('the mind reads the things, the Souls and the open places its client lists', () => {
  const look = { here: [`commons-podium (${ID(37)}, 8.2 m)`, `long table (${ID(42)}, 7 m)`], souls_near: ['Bomar (1 m)', 'body 2 (3 m)'], to_join: [`the chess table (${ID(64)}, 19 m) has free places: white. Joining walks you there; leave \`leave ${ID(64)}\`: \`join ${ID(64)}\``] };
  assert.deepEqual(idsHere(look), [ID(37), ID(42)]);
  assert.deepEqual(namesNear(look), ['Bomar', 'body 2']);
  assert.equal(joinHere(look), ID(64));
  assert.equal(joinHere({}), null);
});

test('each turn is the client\'s own commands on what it answered', async () => {
  const said = [], cli = async (...w) => { said.push(w.join(' ')); return w[0] === 'look' ? { here: [`a (${ID(1)}, 2 m)`], souls_near: ['Bomar (1 m)'] } : w[0] === 'find' ? { found: [{ id: ID(2), metres: 4 }, { id: ID(3), metres: 5 }] } : { ok: true }; };
  await act({ kind: 'walk', pick: 1 }, { cli }); await act({ kind: 'walk', pick: 0 }, { cli }); await act({ kind: 'sit', pick: 1 }, { cli }); await act({ kind: 'say', pick: 0 }, { cli });
  assert.deepEqual(said, ['look', `act walk:${ID(1)}`, 'find table --limit 12', `act walk:${ID(2)}`, 'find free chair --limit 12', `act sit:${ID(2)} sit:${ID(3)}`, 'look', 'say --to Bomar Good to see you here.']);
});

test('a pair\'s carry stops at the first refusal and lets the crew go', async () => {
  const said = [], mk = (who) => async (...w) => { said.push(`${who} ${w.join(' ')}`); return w[0] === 'find' ? { found: [{ id: ID(9) }] } : w[1] === 'offer' ? { ok: true, crew: 'c1' } : w[1] === 'lift' ? { ok: false, code: 'carry-crew-too-small' } : { ok: true }; };
  const partner = { name: 'Bomar', cli: mk('b'), busy: false };
  const got = await act({ kind: 'carry', pick: 0 }, { cli: mk('a'), partner, load: { name: 'joist almar', at: [1, 2], trips: 0 }, nap: async () => {} });
  assert.deepEqual([got.did, got.code, partner.busy], ['carry-lift-refused', 'carry-crew-too-small', false]);
  assert.deepEqual(said.slice(-3), [`a carry lift c1 ${ID(9)}`, 'a carry leave c1', 'b carry leave c1']);
});

test('a partner accepts once the offer has reached it, and leaves only a crew it joined', async () => {
  const run = async (late) => {
    let asked = 0; const said = [], cli = async (...w) => { said.push(`a ${w[1]}`); return w[0] === 'find' ? { found: [{ id: ID(9) }] } : { ok: true, crew: 'c1' }; };
    const partner = { name: 'Bomar', busy: false, cli: async (...w) => { said.push(`b ${w[1]}`); return w[1] === 'accept' && asked++ < late ? { ok: false, code: 'carry-no-offer' } : { ok: true, crew: 'c1' }; } };
    const got = await act({ kind: 'carry', pick: 0 }, { cli, partner, load: { name: 'joist almar', at: [1, 2], trips: 0 }, nap: async () => {} });
    return [got.did, said.filter((x) => x === 'b accept').length, said.includes('b leave')];
  };
  assert.deepEqual(await run(2), ['carry', 3, true]);
  assert.deepEqual(await run(99), ['carry-accept-refused', 11, false]);
});

test('names are a hundred single words, and loads lie clear of solid things and of each other', () => {
  assert.equal(new Set(Array.from({ length: 100 }, (_, i) => nameOf(i))).size, 100);
  const facts = { things: [{ world: [10_000, 0, 0, 0], solids: [[0, 0, 3000, 3000]] }, { world: [0, 0, 0, 0], shape: {}, solids: [[-9000, 9000, 500, 500]] }] }, spots = clearSpots(facts, 20);
  assert.equal(spots.length, 20);
  for (const [k, p] of spots.entries()) { assert.ok(Math.hypot(p[0] - 10, p[1]) > 5 && Math.hypot(p[0] + 9, p[1] - 9) > 2); for (const q of spots.slice(k + 1)) assert.ok(Math.hypot(p[0] - q[0], p[1] - q[1]) >= 4); }
});

test('the report counts the unanswered, the refused, the stuck and the late, and the table names a failed arm', () => {
  assert.equal(quantile([3, 1, 2, 4], 0.5), 2); assert.equal(quantile([], 0.5), null);
  const hist = (count, over) => ({ count, mean_us: 2000, p50_us: 1000, p99_us: 9000, max_us: 60_000, over_250_ms: over, over_500_ms: 0, overruns: 0 });
  const h = (n, over) => ({ written: n, ticks: hist(n * 20, 0), over_budget: over, last_tick_us: { bodies: 1500, commit: 500 }, phases: { bodies: hist(n * 20, 0) }, parts: { commit: hist(5, 0) }, tick_lag: hist(n * 20, 0), stream_named: hist(n, over), stream_behind_ms: 300, memory: { in_use_bytes: 400 << 20, held_bytes: 500 << 20 } });
  const r = (q, more) => ({ q, verb: 'dev:walk', sent: 10_000, first: 10_050, answer: 'receipt', reason: null, end: 12_000, expected: null, ended: true, ...more });
  const s = summary({ arm: { n: 2, arm: 'even', repeat: 1 }, options: {}, plan: { acts: 4 }, window: [0, 60_000], collectedAt: 200_000, partyAt: 50_000, turns: [{ did: 'walk', lateMs: 5 }], commands: [{ i: 0, at: 9_900, ms: 200, op: 'act', ok: true, code: null, sequence: 1 }],
    samples: [{ t: 0, h: h(1, 0) }, { t: 60_000, h: h(30, 2) }],
    souls: [{ i: 0, receipts: [r(1), r(2, { first: null, answer: null, end: null, ended: false })], status: { apply: {}, syncs: [] } },
      { i: 1, receipts: [r(1, { answer: 'refused', reason: 'claim-taken' }), r(2, { answer: 'accepted', end: null, ended: false, expected: new Date(20_000).toISOString() }), r(3, { sent: 70_000 })], status: { apply: {}, syncs: [] } }] });
  assert.deepEqual([s.intents.sent, s.intents.unanswered.length, s.intents.stuck.length, s.intents.refusals], [4, 1, 1, { 'dev:walk claim-taken': 1 }]);
  assert.deepEqual([s.intents.commandToFirstMs.p50, s.ticks.inWindow, s.stream.over250Ms], [150, 580, 2]);
  assert.deepEqual(s.perSoul.map((x) => [x.sent, x.firstP50, x.unanswered, x.stuck, x.refusals]), [[2, 50, 1, 0, {}], [2, 50, 0, 1, { 'dev:walk claim-taken': 1 }]]);
  assert.match(table([{ arm: { n: 50, arm: 'uneven', repeat: 2 }, error: 'worldd ended' }]), /\| 50 uneven 2 \| failed: worldd ended \|/);
  assert.equal(table([{ ...s, programs: {} }]).split('\n')[2].split('|').length, 20);
});
