import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { worldBudgetFor, worstCallUsd, turnReservation, priceDriftOf, tokensUsd, WORLD_BUDGET_DEFAULTS as K } from './world-budget.mjs';

const tmp = () => mkdtempSync(join(tmpdir(), 'pt-budget-'));
const rows = (file) => readFileSync(file, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
const kinds = (file) => rows(file).map((r) => r.kind);
const copyOf = (file) => { const to = join(tmp(), 'copy.jsonl'); writeFileSync(to, readFileSync(file)); return to; };

test('#1098 on the live turns, every reservation covers the turn\'s real cost, and the next-call assumptions held', () => {
  const { sessions } = JSON.parse(readFileSync(new URL('./fixtures/1098-live-turns.json', import.meta.url), 'utf8'));
  let checked = 0;
  for (const [name, turns] of Object.entries(sessions)) {
    let ctx = null;
    for (const t of turns) {
      const plan = turnReservation(ctx, K);
      assert.ok(t.costUsd <= plan.usd, `${name} turn ${t.turn}: cost ${t.costUsd} > reservation ${plan.usd} (${plan.basis})`);
      assert.ok(plan.capUsd < plan.usd && plan.capUsd >= K.minTurnCapUsd, `${name} turn ${t.turn}: CLI cap ${plan.capUsd}`);
      let prev = ctx;
      for (const [c, out] of t.calls) {
        assert.ok(out <= K.maxOutputTokens, `${name}: output ${out}`);
        if (prev == null) assert.ok(c <= K.maxContextTokens, `${name}: first-call context ${c}`);
        else assert.ok(c <= prev + K.maxObservationTokens + K.maxOutputTokens, `${name}: context grew ${c - prev}`);
        prev = c + out;
      }
      ctx = prev; checked++;
    }
  }
  assert.equal(checked, 12);
});

test('#1098 the margin is a worst-case uncached Sonnet call: every context token written to the 1 h cache, plus the most output', () => {
  assert.equal(worstCallUsd({ maxContextTokens: 60_000, maxOutputTokens: 4_096 }), 0.28096);   // 60k x $4/M + 4096 x $10/M
  const b = worldBudgetFor(tmp());
  assert.equal(b.marginUsd, 0.28096); assert.equal(b.reserveUsd, 0.48096, 'the turn cap ($0.20) plus that call');
});

test('#1098 world budget: refuse on what is spent, wait on what is in flight, settle with the real cost', async () => {
  const run = tmp(), b = worldBudgetFor(run, { capUsd: 0.8, turnCapUsd: 0.1, maxContextTokens: 10_000, maxOutputTokens: 1_000 });   // reserve 0.1 + 0.05 = 0.15
  assert.equal(worldBudgetFor(run), b, 'one ledger per world');
  const held = await Promise.all([1, 2, 3, 4, 5].map((i) => b.reserve('s' + i)));   // 5 x 0.15 = 0.75 <= 0.8
  assert.ok(held.every((h) => h.ok)); assert.equal(b.reservedUsd, 0.75);
  let sixth = null; const p = b.reserve('s6').then((h) => { sixth = h; });
  await new Promise((r) => setImmediate(r)); assert.equal(sixth, null, 'a turn that collides only with turns in flight waits');
  b.settle(held[0], 0.02); await p; assert.equal(sixth.ok, true, 'and runs once one settles');
  for (const h of held.slice(1)) b.settle(h, 0.1); b.settle(sixth, null);   // unknown cost: the whole reservation
  assert.equal(b.spentUsd, 0.57); assert.equal(b.reservedUsd, 0);
  const r = await b.reserve('s7'); assert.equal(r.ok, true);   // 0.57 + 0.15 = 0.72
  b.settle(r, 0.15); assert.equal((await b.reserve('s8')).ok, false, '0.72 spent + 0.15 would pass 0.8');
  assert.deepEqual(kinds(join(run, 'budget.jsonl')).filter((k) => k !== 'reserved' && k !== 'settled'), ['opened', 'waiting', 'refused']);
  assert.throws(() => worldBudgetFor(tmp(), { capUsd: 1.5 }), /\(0, 1\]/, 'never above the repo rule of $1 per world');
});

test('#1098 the ledger is read back when a run starts: settled spend and unsettled reservations of the last 24 h count', async () => {
  const dir = tmp(), file = join(dir, 'shared-world.jsonl'), old = new Date(Date.now() - 25 * 3600 * 1000).toISOString(), recent = new Date().toISOString();
  writeFileSync(file, [{ t: old, run: 'a', kind: 'settled', id: 1, costUsd: 0.7 }, { t: recent, run: 'a', kind: 'reserved', id: 2, usd: 0.2 }, { t: recent, run: 'a', kind: 'settled', id: 2, costUsd: 0.1 },
    { t: recent, run: 'a', kind: 'reserved', id: 3, usd: 0.2 }].map((r) => JSON.stringify(r)).join('\n') + '\n');
  const b = worldBudgetFor(join(dir, 'run-b'), { file, turnCapUsd: 0.2, maxContextTokens: 10_000, maxOutputTokens: 1_000 });
  assert.equal(b.spentUsd, 0.3, 'the 25 h old row is outside the window; the crashed reservation counts in full');
  assert.equal(rows(file).at(-1).priorSpentUsd, 0.3);
  const a = await b.reserve('ada'); b.settle(a, 0.3); assert.equal(b.spentUsd, 0.6);
  assert.equal((await b.reserve('bo')).ok, true, '0.6 + 0.25 <= 0.9'); assert.equal(worldBudgetFor(join(dir, 'run-c'), { file }), b, 'same world file, same ledger in this process');
});

test('#2381 tokens priced at the published rates', () => {
  // gpt-5.2-codex per million: input $1.75, cached input $0.175, output (reasoning too) $14
  assert.equal(tokensUsd({ inputTokens: 100_000, cachedTokens: 80_000, outputTokens: 1_000, reasoningTokens: 500 }), (20_000 * 1.75 + 80_000 * 0.175 + 1_500 * 14) / 1e6);
});

test('#1098 the coded prices reproduce what the CLI reports, and a difference is flagged', () => {
  // Token counts and costUSD from a live claude-sonnet-5-5 result line (costBasis "list")
  const live = { 'claude-sonnet-5-5': { inputTokens: 16, outputTokens: 1615, cacheReadInputTokens: 298278, cacheCreationInputTokens: 18140, cacheCreationEphemeral1hInputTokens: 18140, cacheCreationEphemeral5mInputTokens: 0, costUSD: 0.1185698 } };
  assert.equal(priceDriftOf(live), null);
  assert.deepEqual(priceDriftOf(live, { input: 3, uncachedInput: 6, cacheRead: 0.3, output: 15 }), { model: 'claude-sonnet-5-5', reportedUsd: 0.11857, pricedUsd: 0.222596 });
  assert.equal(priceDriftOf(undefined), null);
});

test('#1098 a killed turn holds its reservation until its real cost is known, also for a later run; an oversized call ends the turns', async () => {
  const run = tmp(), b = worldBudgetFor(run), file = join(run, 'budget.jsonl'), round = (n) => Math.round(n * 1e6) / 1e6;
  b.settle(await b.reserve('ada'), 0.12); const killed = await b.reserve('ada', { contextTokens: 30_022 }); b.settle(killed, null);
  assert.equal(b.spentUsd, round(0.12 + killed.usd)); assert.equal(rows(file).at(-1).known, false);
  assert.equal(worldBudgetFor(join(tmp(), 'later'), { file: copyOf(file) }).spentUsd, b.spentUsd);
  b.release('ada', killed.usd - 0.05, 'the session total came', { keptUsd: 0.05 });
  assert.equal(b.spentUsd, 0.17); assert.equal(worldBudgetFor(join(tmp(), 'last'), { file: copyOf(file) }).spentUsd, 0.17, 'a released row reads back too');
  b.exceeded('ada', 'first-call context 70002 tokens');
  const no = await b.reserve('bo'); assert.equal(no.ok, false); assert.match(no.reason, /exceeded the sized worst case \(first-call context 70002 tokens/);
});
