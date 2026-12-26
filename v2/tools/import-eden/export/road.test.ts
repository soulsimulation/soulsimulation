// #4932: a street whose template says how it is driven comes out of the export as a road the engine reads (field 120,
// v2/crates/replica/src/road.rs); one that says nothing, or `no`, comes out as it did.
//
// Run: node --test v2/tools/import-eden/export/road.test.ts
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

test('a street says whether it is driven both ways or one, and on which side', () => {
  const dir = mkdtempSync(join(tmpdir(), 'export-road-'));
  try {
    const drives: Record<string, object> = { plain: {}, no: { drive: 'no' }, both: { drive: 'both' }, along: { drive: 'along' }, left: { drive: 'both', side: 'left' } };
    const ops = Object.entries(drives).map(([name, drive], i) => ({
      op: 'place', def: 'core/street@1', name, params: { material: 'asphalt', kerb: false, ...drive }, shape: { path: [[-30, i * 10 - 20], [30, i * 10 - 20]], width: 8 },
    }));
    writeFileSync(join(dir, 'template.json'), JSON.stringify({ schema: 'genesis/1', name: 'Roads', constants: { extent: 50, ground: 'land' }, batches: [{ group: 'roads', ops }] }));
    execFileSync(process.execPath, [join(import.meta.dirname, 'export.ts'), '--template', join(dir, 'template.json'), '--out', join(dir, 'facts.json')], { stdio: ['ignore', 'ignore', 'inherit'] });
    const things = JSON.parse(readFileSync(join(dir, 'facts.json'), 'utf8')).things as { name?: string; shape?: { path?: unknown; width?: number; road?: number[] } }[];
    const got = Object.fromEntries(things.filter((t) => t.name && t.name in drives).map((t) => { assert.ok(t.shape?.path && t.shape.width === 8000); return [t.name, t.shape.road]; }));
    assert.deepEqual(got, { plain: undefined, no: undefined, both: [2], along: [1], left: [2, 1] });
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
