// node --test tools/world-launcher/shed.test.mjs — lane srv-shed (LOAD-CONTRACT §2b, decision 7, Gene 2026-10-31 13:40Z):
// shedding follows the world's level, not a count; long-polls over their ceiling are held, not bounced; refusals carry
// words. Fake worlds on a free block of ports.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { listenTimeoutMs, soulCeilings, SOUL_CEILINGS } from './flood.mjs';
import { metricsText } from './metrics.mjs';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const soulReq = (tok, m = 'GET', ip) => ({ method: m, headers: { authorization: `Bearer sim_s_${tok}_x`, ...(ip ? { 'x-forwarded-for': ip } : {}) } });

/** Stage B mix (tools/bench/capacity/bench.mjs --load stageb): a read every 3–5 s, an act every 15–30 s, one listener
 *  per Soul, every Soul from its own address, no read workers (every read is main's: the budget's worst case). */
function stageB(c, { n, seconds, slug = 'w', level = 'green', stepMs = 50, clock, rnd = mulberry(7), sync = false }) {
  const out = { requests: 0, refused: {}, listens: [] };
  const souls = Array.from({ length: n }, (_, i) => ({ i, ip: `10.0.${i >> 8}.${i & 255}`, read: sync ? 0 : rnd() * 4000, act: sync ? 0 : rnd() * 22_500 }));
  for (const s of souls) { const l = c.check(soulReq(`s${s.i}`, 'GET', s.ip), slug, '/v1/edge/wait', true, { level }); assert.ok(l && !l.refuse && !l.hold, 'one listener per Soul is admitted'); out.listens.push(l); }
  const end = clock.t + seconds * 1000;
  for (; clock.t < end; clock.t += stepMs) {
    for (const s of souls) {
      for (const [k, path, m, every] of [['read', '/v1/edge/here', 'GET', () => 3000 + rnd() * 2000], ['act', '/v1/edge/act', 'POST', () => 15_000 + rnd() * 15_000]]) {
        if (clock.t < s[k]) continue;
        s[k] = clock.t + every(); out.requests++;
        const r = c.check(soulReq(`s${s.i}`, m, s.ip), slug, path, true, { level });
        if (r?.refuse) { const key = `${r.refuse.body.code}/${r.refuse.body.limit?.scope}`; out.refused[key] = (out.refused[key] ?? 0) + 1; } else r?.release();
      }
    }
  }
  out.listens.forEach((l) => l.release());
  return out;
}
function mulberry(a) { return () => { a |= 0; a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }

test('N=100 Stage B mix at the shipped defaults: the world budget never trips (it is a safety ceiling; the level sheds first)', () => {
  const clock = { t: 0 }, c = soulCeilings({ now: () => clock.t, log: () => {} });
  const r = stageB(c, { n: 100, seconds: 600, clock });
  console.log(`# stageb N=100, 600 s, no read workers: ${r.requests} heavy requests (${(r.requests / 600).toFixed(1)}/s vs budget ${SOUL_CEILINGS.worldBudgetRps}/s), refused ${JSON.stringify(r.refused)}`);
  assert.deepEqual(r.refused, {});
  // the worst burst: every Soul reads and acts in the same 50 ms (a reconnect wave after a restart): 200 at once, within the 2 s burst
  const w = stageB(c, { n: 100, seconds: 1, clock, sync: true, slug: 'w2' });
  assert.deepEqual(w.refused, {}, 'a synchronised wave of 100 Souls');
  // where it would first trip (sustained): the budget is 200/s, the mix ~0.3/s per Soul, so a few hundred Souls more than N=100
  const trips = [300, 600, 800].map((n) => { const cl = { t: 0 }, cc = soulCeilings({ now: () => cl.t, log: () => {} }); return [n, stageB(cc, { n, seconds: 120, clock: cl, stepMs: 100 }).refused['world.busy/world'] ?? 0]; });
  console.log(`# stageb: budget refusals in 120 s by N: ${trips.map(([n, k]) => `N=${n}: ${k}`).join(', ')}`);
  assert.equal(trips[0][1], 0, 'N=300 is still under the budget');
});

test('listen holds: over the ceiling it waits for a slot (served on release), refused only after the hold or at once at red/black', async () => {
  const c = soulCeilings({ log: () => {}, limitsFor: () => ({ soulListen: 1, listenHoldMs: 300, listenHeldMax: 2 }) });
  const listen = (tok, opts = {}) => c.check(soulReq(tok), 'w', '/v1/edge/inbox/listen', false, { deadlineMs: 25_000, ...opts });
  const a = listen('a'); assert.ok(a.cls === 'listen' && !a.hold);
  const b = listen('a'); assert.ok(b.hold, 'held, not refused');
  const pb = b.hold(); await sleep(40); a.release();
  const got = await pb; assert.ok(got && !got.refuse && got.cls === 'listen', 'served once the slot freed');
  // nothing frees: refused after the hold, with words and retryAfterMs; the code stays soul.busy
  const s0 = performance.now(), late = await listen('a').hold(), waited = performance.now() - s0;
  assert.equal(late.refuse.status, 429); assert.equal(late.refuse.body.code, 'soul.busy');
  assert.ok(waited >= 280 && waited < 1000, `${waited} ms`);
  assert.match(late.refuse.body.message, /^This Soul already holds 1 listening connections .*wait 5 s/); assert.equal(late.refuse.body.retryAfterMs, 5000);
  // at red/black: refused at once (no hold)
  for (const level of ['red', 'black']) { const r = listen('a', { level }); assert.equal(r.refuse?.body.code, 'soul.busy', level); assert.match(r.refuse.body.message, new RegExp(`very busy: ${level}`)); }
  // at most listenHeldMax held at once per world: past it, refused at once
  const h1 = listen('a').hold(), h2 = listen('a').hold(), third = listen('a');
  assert.equal(third.refuse?.body.code, 'soul.busy');
  got.release(); const one = await Promise.race([h1, h2]); assert.ok(one && !one.refuse); one.release();
  await Promise.all([h1, h2]).then((xs) => xs.forEach((x) => x.release?.()));
  // the client hung up while held: answered with nothing, counted as gone
  const keep = listen('a'); assert.ok(!keep.hold); const g = await listen('a').hold(() => true); assert.equal(g, null); keep.release();
  const st = c.held('w');
  assert.equal(st.served, 3); assert.equal(st.refused, 1); assert.equal(st.gone, 1); assert.equal(st.ended, 5); assert.equal(st.now, 0); assert.ok(st.seconds > 0.3);
  assert.equal(c.refused('w')['soul.busy'], 4, 'after the hold, red, black, past the held cap');
  // metrics
  const m = metricsText({ worlds: [{ slug: 'w', status: 'running', listenHeld: st }] });
  assert.match(m, /sim_world_listen_held_total\{world="w",outcome="served"\} 3/); assert.match(m, /sim_world_listen_held_seconds_count\{world="w"\} 5/);
  assert.match(m, /# TYPE sim_world_listen_held_seconds summary\nsim_world_listen_held_seconds_sum\{world="w"\} /);
});

test('listen holds: the oldest listener on the key is released first once it is past its own deadline (+5 s grace)', async () => {
  let t = 0; const c = soulCeilings({ now: () => t, log: () => {}, limitsFor: () => ({ soulListen: 2, listenHoldMs: 500 }) });
  const evicted = [];
  const listen = (name, deadlineMs, onEvict) => { const r = c.check(soulReq('k'), 'w', '/v1/edge/wait', false, { deadlineMs, evict: () => { evicted.push(name); onEvict?.(); } }); return r; };
  const old = listen('old', 1000, () => setTimeout(() => old.release(), 20)), young = listen('young', 55_000);
  t += 3000;   // old asked for 1 s: past its deadline only after its 5 s grace
  const early = listen('x', 25_000); assert.ok(early.hold); assert.deepEqual(evicted, []);
  t += 3500;   // 6.5 s: old is past 1 s + 5 s; young is not
  const r = await early.hold(); assert.ok(r && !r.refuse, JSON.stringify(r?.refuse?.body)); assert.deepEqual(evicted, ['old']);
  // a listener released synchronously frees its slot within the same check
  const c2 = soulCeilings({ now: () => t, log: () => {}, limitsFor: () => ({ soulListen: 1 }) });
  const first = c2.check(soulReq('q'), 'w', '/v1/edge/inbox/listen', false, { deadlineMs: 0, evict: () => first.release() });
  t += 6000; const next = c2.check(soulReq('q'), 'w', '/v1/edge/inbox/listen', false, { deadlineMs: 25_000 }); assert.ok(next && !next.hold && !next.refuse);
  young.release(); r.release(); next.release();
  assert.equal(listenTimeoutMs('/v1/edge/wait', '?timeout=10'), 10_000); assert.equal(listenTimeoutMs('/v1/edge/wait', ''), 25_000);
  assert.equal(listenTimeoutMs('/v1/edge/inbox/listen', '?timeoutMs=50000'), 50_000); assert.equal(listenTimeoutMs('/v1/edge/inbox/listen', '?timeoutMs=999999'), 55_000);
});

test('refusals carry words: every ceiling refusal has a message a person can read and retryAfterMs; the codes are kept', () => {
  let t = 0; const c = soulCeilings({ now: () => t, log: () => {}, limitsFor: () => ({ ipPer10s: 1, worldBudgetRps: 1, accountHeavyPerMin: 4, listenHoldMs: 0, soulListen: 1 }) });
  const bodies = [];
  c.check(soulReq('a', 'GET', '1.1.1.1'), 'w', '/v1/edge/receipts/r', true).release(); bodies.push(c.check(soulReq('a', 'GET', '1.1.1.1'), 'w', '/v1/edge/receipts/r', true).refuse.body);
  c.check(soulReq('b', 'POST'), 'w', '/v1/edge/act', false).release(); c.check(soulReq('c', 'POST'), 'w', '/v1/edge/act', false).release(); bodies.push(c.check(soulReq('d', 'POST'), 'w', '/v1/edge/act', false).refuse.body);
  t += 10_000; const l = c.check(soulReq('e'), 'w', '/v1/edge/wait', false); bodies.push(c.check(soulReq('e'), 'w', '/v1/edge/wait', false).refuse.body); l.release();
  t += 10_000; for (let i = 0; i < 2; i++) c.check(soulReq(`f${i}`), 'w2', '/v1/edge/here', false).release(); bodies.push(c.check(soulReq('f2'), 'w2', '/v1/edge/here', false).refuse.body);
  bodies.push(c.chargeWorld('w2').refuse.body);
  assert.deepEqual(bodies.map((b) => b.code), ['client.rate', 'world.busy', 'soul.busy', 'world.busy', 'world.busy']);
  for (const b of bodies) {
    assert.ok(/^[A-Z][^;]+ (wait|slow down for) \d+ s/.test(b.message), b.message);
    assert.ok(Number.isInteger(b.retryAfterMs) && b.retryAfterMs >= 1000 && b.retry_after >= 1, JSON.stringify(b));
    assert.ok(b.limit?.scope, JSON.stringify(b));
  }
});
