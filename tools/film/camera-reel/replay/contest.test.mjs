// camera-reel/replay/contest.test.mjs: a whole contest over a tiny made-up world, from the command to its files.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { FORMAT, save, standsIn } from './recording.mjs';

/** Who paints when, s. */
const DOES = { 'a.0': [[2, 30], [40, 80]], 'b.0': [[5, 60]], 'c.0': [[8, 20], [50, 84]] };
/** Three Souls 30 m apart, one house, and what each of them does: 85 s, the shortest that has a moment to open at. */
function tiny(seconds = 85) {
  const T0 = 1.8e15, us = (t) => T0 + t * 1e6, tick = T0 / 50_000, ids = ['a.0', 'b.0', 'c.0'], drawn = (id) => `v2_${id[0]}_0_c`, x = (k) => k * 30;
  const node = (id, more) => ({ id, kind: 'eden:thing', parent: 'w.1', slot: null, pos: [0, 0, 0], rot: [1 << 30, 0, 0, 0], at: null, ...more });
  const nodes = [node('w.1', { kind: 'eden:ground', parent: null }), node('w.2', { kind: 'eden:hall', pos: [15e6, 0, 40e6], solids: [[0, 0, 0, 0, 1000, 1000, 1000]] }), ...ids.map((id, k) => node(id, { kind: 'souls:body@1', pos: [x(k) * 1e6, 0, 0], soul: `soul-${id[0]}` }))];
  const act = (body, run, from, to) => [{ t: 'act', at: us(from), body, run, thing: null }, { t: 'move', at: us(from), move: { run, body, name: 'souls:paint', start: us(from), ends: [us(to), us(to)], target: null, limbs: [], contact: null } }, { t: 'acted', at: us(to), body, run, how: 'souls:done' }];
  const told = ids.flatMap((id) => DOES[id].flatMap(([from, to], k) => act(id, `${id}${k}`, from, to))).sort((p, q) => p.at - q.at);
  const parts = Array.from({ length: seconds * 2 }, (_, k) => ({ number: k + 1, hash: null, from: us(k / 2), to: us((k + 1) / 2), nodes: [], removed: [], samples: [], moves: [], runEnds: [], told: told.filter((e) => e.at > us(k / 2) && e.at <= us((k + 1) / 2)) }));
  const chunks = Array.from({ length: seconds }, (_, s) => ({ fromTick: tick + s * 20, toTick: tick + s * 20 + 20, take: { dt: .05, ticks: 20, startTick: tick + s * 20, tracks: Object.fromEntries(ids.map((id, k) => [drawn(id), [[0, x(k) * 1000, 0, 0, 0], [20, x(k) * 1000, 0, 0, 0]]])), changes: ids.flatMap((id) => [[0, drawn(id), 'present', true], [0, drawn(id), 'activity', DOES[id].some(([from, to]) => s >= from && s < to) ? 'paint' : 'idle']]) } }));
  const records = [{ tick, records: Object.fromEntries(ids.map((id) => [drawn(id), { id: drawn(id), kind: 'human', def: 'human', body: { family: 'humanoid', model: 'm', params: { height: 1.7 } }, human: { soul: `s_${id[0]}` } }])) }];
  const r = { format: FORMAT, name: 'tiny', fromUs: T0, toUs: us(seconds), chunks, records, first: { nodes, removed: [] }, parts, sleeps: [], told };
  return { ...r, stands: standsIn(r) };
}

test('a contest runs to its end and leaves its table and scores, which a verdict reads', () => {
  const dir = mkdtempSync(join(tmpdir(), 'contest-')), rec = join(dir, 'tiny.rec'), out = join(dir, 'out'), read = (f) => readFileSync(join(out, f), 'utf8'); save(rec, tiny());
  const contest = (...args) => execFileSync(process.execPath, [fileURLToPath(new URL('./contest.mjs', import.meta.url)), ...args], { encoding: 'utf8', stdio: 'pipe' });
  try {
    contest('--rec', rec, '--name', 'a tiny world', '--out', out, '--directors', 'today', '--seeds', '2', '--no-rates', '--openings', '1', '--jobs', '1', '--camera', '1');
    const { table: { today }, reference } = JSON.parse(read('scores.json')), text = read('table.md');
    assert.ok(JSON.parse(read('shots.json')).lists.some((l) => l.what === 'whole' && l.shots.some((s) => s.souls.length)), 'it films somebody');
    assert.match(text, /^\| mineTie \|.* not judged \(1 moments\) \|$/m); assert.doesNotMatch(text, /NaN|undefined/); assert.equal(today.mine.mineTie.took.length, 10); assert.equal(today.best.length, 2); assert.ok(reference.whole > .9);
    assert.ok(JSON.parse(read('shots.json')).reference.length > 0, 'the best path is kept');
    assert.match(contest('--verdict', join(out, 'scores.json')), /^today: \w+.*\ntoday against random, Souls: /m);
  } finally { rmSync(dir, { recursive: true }); }
});
