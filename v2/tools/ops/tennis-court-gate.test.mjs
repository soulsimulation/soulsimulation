// The one-off edit that gives a world imported with core-tennis-court@1 the gate in its courts' fence
// (tennis-court-gate.mjs): the target rows from the exporter on main's Eden template, the @1 rows from the fixture.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { exportFacts } from '../../../tools/playtest/arena/new-engine/world.mjs';
import { BATCH_MOST, COURTS, batchesOf, courtRows, gateOps } from './tennis-court-gate.mjs';

const { courts: was, gated } = JSON.parse(readFileSync(new URL('./tennis-court-gate.fixture.json', import.meta.url), 'utf8')), befores = [was, gated];
const tmp = mkdtempSync(join(tmpdir(), 'tennis-court-gate-test-'));
let now;
try { now = courtRows(JSON.parse(readFileSync(exportFacts('worlds/templates/eden-2026.json', join(tmp, 'eden.facts.json'), 'content/worlds/eden/map.json'), 'utf8'))); }
finally { rmSync(tmp, { recursive: true, force: true }); }

const text = (v) => Buffer.from(v.hex, 'hex').toString();
const named = (name) => ({ hex: createHash('sha256').update(name).digest('hex') });
/** A world export (`souls-world/1`) holding both courts with `rows`, and a bench. */
const world = (rows) => ({ nodes: [
  ...COURTS.map((name, i) => ({ id: `c-${i + 1}`, kind: 'eden:tennis_court', fields: { 4: named(name), ...structuredClone(rows[name]) } })),
  { id: 'b-1', kind: 'eden:bench', fields: { 4: named('bench'), 12: [] } },
] });

test('the rows: @1 (fixture) a fence of four runs, @2 six runs with a gap each end, main\'s template the net between its posts too', () => {
  for (const name of COURTS) {
    assert.equal(text(was[name][2]), 'core-tennis-court@1');
    for (const rows of [gated, now]) assert.equal(text(rows[name][2]), 'core-tennis-court@2');
    assert.notEqual(was[name][3].hex, now[name][3].hex);
    assert.match(now[name][3].hex, /^[0-9a-f]{64}$/);
    assert.deepEqual([was, gated, now].map((rows) => rows[name][12].length), [6, 8, 9]);
    assert.deepEqual(gated[name][12].slice(0, 3), was[name][12].slice(0, 3), 'the gate left the net posts and the west fence as they were');
    // #11222: the posts stand where they are drawn, the net's box reaches from one to the other, and the fence is as it was
    const [a, b, net] = now[name][12], [x, z, thick, half, , low, high] = net;
    assert.deepEqual([x, z, thick, low, high], [(a[0] + b[0]) / 2, a[1], 40, 0, 910]);
    assert.deepEqual([x - half, x + half], [a[0], b[0]]);
    assert.deepEqual(now[name][12].slice(3), gated[name][12].slice(2));
  }
});

test('a world with both courts at @1: two courts, three sets each, one batch under 4,096 bytes', () => {
  const { ops, courts, other, missing } = gateOps(world(was), befores, now);
  assert.deepEqual(courts, COURTS);
  assert.deepEqual(other, []);
  assert.deepEqual(missing, []);
  assert.deepEqual(ops, COURTS.flatMap((name, i) => [2, 3, 12].map((f) => ({ op: 'set', node: `c-${i + 1}`, field: f, value: now[name][f] }))));
  const batches = batchesOf(ops);
  assert.equal(batches.length, 1);
  assert.ok(Buffer.byteLength(JSON.stringify(batches[0])) <= BATCH_MOST);
});

test('a world whose courts have the gate and not the net: their solids alone are set, and then nothing', () => {
  const w = world(gated), { ops, ...said } = gateOps(w, befores, now);
  assert.deepEqual(said, { courts: COURTS, other: [], missing: [] });
  assert.deepEqual(ops, COURTS.map((name, i) => ({ op: 'set', node: `c-${i + 1}`, field: 12, value: now[name][12] })));
  assert.equal(batchesOf(ops).length, 1);
  for (const o of ops) w.nodes.find((n) => n.id === o.node).fields[o.field] = o.value;
  assert.deepEqual(gateOps(w, befores, now), { ops: [], courts: [], other: [], missing: [] });
});

test('a world already as the template has it sends nothing (a second run)', () => {
  const r = gateOps(world(now), befores, now);
  assert.deepEqual(r, { ops: [], courts: [], other: [], missing: [] });
  assert.deepEqual(batchesOf(r.ops), []);
});

test('a court whose rows were edited is named other and left alone; a court the world lacks is named missing', () => {
  const w = world(was);
  w.nodes[1].fields[12][0][0] += 100;
  w.nodes.splice(0, 1);
  assert.deepEqual(gateOps(w, befores, now), { ops: [], courts: [], other: ['sports-tennis-2'], missing: ['sports-tennis-1'] });
});

test('an edit larger than the limit goes one court per batch', () => {
  const { ops } = gateOps(world(was), befores, now);
  const batches = batchesOf(ops, 100);
  assert.deepEqual(batches.map((b) => b.map((o) => o.node)), [['c-1', 'c-1', 'c-1'], ['c-2', 'c-2', 'c-2']]);
});
