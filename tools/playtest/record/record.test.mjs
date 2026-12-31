// #1774: a run's full record and #1752's measures read from it (record.mjs).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { windowsOf, measureWindow, itemFor, finishRunRecord } from './record.mjs';

const T0 = Date.parse('2026-11-10T12:00:00Z');
const battery = { battery: 'b', items: [{ id: 'sit-down', instruction: 'Sit down.', check: { posture: 'seated' } }, { id: 'bandstand', instruction: 'Walk to the bandstand.', check: { place: ['g-eden-bandstand'] } }] };
const snap = (t, place, posture, receipts = []) => ({ t: new Date(t).toISOString(), place, placeIds: [place], bodyPosture: posture, receipts });
const evidence = [
  { requestId: 'sol-001', seat: 'sol', text: 'sit down', channel: 'chat', sentAt: new Date(T0).toISOString(), cutoffAt: new Date(T0 + 50000).toISOString(), cutoffReason: 'turn-complete', firstBodyChangeAt: new Date(T0 + 31000).toISOString(),
    samples: [snap(T0 + 500, 'field', 'standing'), snap(T0 + 45000, 'field', 'seated', [{ id: 'rcpt_1', phase: 'started', capability: 'sit-ground:here' }])], receipts: [{ id: 'rcpt_1', phase: 'started', capability: 'sit-ground:here' }] },
  { requestId: 'sol-002', seat: 'sol', text: 'Walk to the bandstand!', channel: 'card', sentAt: new Date(T0 + 60000).toISOString(), cutoffAt: new Date(T0 + 90000).toISOString(), cutoffReason: 'result', resultState: 'done', resultAt: 'x', ackAt: 'y',
    samples: [snap(T0 + 60500, 'field', 'seated'), snap(T0 + 80000, 'g-eden-bandstand', 'standing')], receipts: [] },
  { requestId: 'sol-003', seat: 'sol', text: 'nice!', channel: 'chat', sentAt: new Date(T0 + 95000).toISOString(), cutoffAt: new Date(T0 + 99000).toISOString(), samples: [], receipts: [] },
];

test('instruction windows run from one owner message to the next; each is judged by #1752\'s check on world truth, never the agent\'s words', () => {
  const w = windowsOf(evidence);
  assert.deepEqual(w.map((x) => [x.since - T0, x.until - T0]), [[0, 60000], [60000, 95000], [95000, 99001]]);
  assert.equal(itemFor(battery, ' walk to the Bandstand '), battery.items[1]);
  const e1 = measureWindow({ win: w[0], battery });
  assert.equal(e1.item, 'sit-down'); assert.equal(e1.succeeded, true); assert.equal(e1.judged, true);
  assert.equal(e1.firstMotionMs, 31000);
  const e2 = measureWindow({ win: w[1], battery });
  assert.equal(e2.item, 'bandstand'); assert.equal(e2.succeeded, true); assert.equal(e2.card.closed, true);
  const e3 = measureWindow({ win: w[2], battery });
  assert.equal(e3.judged, false); assert.equal(e3.item, 'sol-003');
});

test('finishRunRecord: per seat the command log, the persona, the evidence and the world log named in record.json; MEASURES.md is #1752\'s report', async () => {
  const run = mkdtempSync(join(tmpdir(), 'pt-record-'));
  const seatDir = join(run, 'seats', 'sol'), commands = join(seatDir, 'commands.jsonl');
  mkdirSync(seatDir, { recursive: true }); writeFileSync(commands, '{}\n'); mkdirSync(join(run, 'evidence')); mkdirSync(join(run, 'server')); mkdirSync(join(run, 'personas', 'sol'), { recursive: true });
  for (const e of evidence) writeFileSync(join(run, 'evidence', `${e.requestId}.json`), JSON.stringify(e));
  writeFileSync(join(run, 'server', 'world.log'), 'boot\n');
  writeFileSync(join(run, 'personas', 'sol', 'turns.jsonl'), '{}\n');
  writeFileSync(join(seatDir, 'turns.jsonl'), JSON.stringify({ turn: 1, reason: 'chat', startedAt: new Date(T0 + 100).toISOString(), wallMs: 30000, usage: { inputTokens: 10, cachedTokens: 0, cacheCreationTokens: 0, outputTokens: 5, costUsd: 0.01 } }) + '\n');
  writeFileSync(join(seatDir, 'transcript.jsonl'), JSON.stringify({ turn: 1, type: 'assistant', message: { id: 'm1', usage: {}, content: [{ type: 'tool_use', name: 'Bash', input: { command: 'node eden.mjs find "a seat"' } }] } }) + '\n');
  const r = await finishRunRecord({ runDir: run, seats: [{ id: 'sol', dir: seatDir, soulId: 's_1', commands }], scenario: { name: 'sit', battery }, world: {} });
  const idx = JSON.parse(readFileSync(join(run, 'record.json'), 'utf8'));
  assert.equal(idx.private, true);
  assert.equal(idx.world.log, 'server/world.log');
  const s = idx.seats[0];
  assert.equal(s.bundle, 'seats/sol/commands.jsonl');
  assert.equal(s.persona.transcript, 'personas/sol/turns.jsonl'); assert.deepEqual(s.evidence, ['evidence/sol-001.json', 'evidence/sol-002.json', 'evidence/sol-003.json']);
  assert.equal(idx.episodes.length, 3);
  const md = readFileSync(join(run, 'MEASURES.md'), 'utf8');
  assert.match(md, /^# Soul Client eval/); assert.match(md, /\*\*Succeeded 2 of 2\.\*\*/, 'the report counts the battery messages it judged');
  assert.equal(r.result.episodes[0].seat.modelTurns, 1);
});

test('#7806: a seat\'s record is the client\'s command log', async () => {
  const run = mkdtempSync(join(tmpdir(), 'pt-record-')), seatDir = join(run, 'seats', 'pip'); mkdirSync(join(seatDir, 'pip'), { recursive: true });
  const commands = join(seatDir, 'pip', 'commands.jsonl'); writeFileSync(commands, '{}\n');
  const lines = [];
  const r = await finishRunRecord({ runDir: run, seats: [{ id: 'pip', dir: seatDir, soulId: 's_1', commands }], log: (l) => lines.push(l) });
  assert.equal(r.index.seats[0].bundle, 'seats/pip/pip/commands.jsonl');
  assert.match(lines.join('\n'), /seat pip: record is the client's command log \(seats\/pip\/pip\/commands.jsonl\)/);
});
