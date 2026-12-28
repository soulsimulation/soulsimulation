import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';

const root = resolve(import.meta.dirname, '../../../..');
const read = (file: string) => JSON.parse(readFileSync(file, 'utf8'));
const camp = join(root, 'worlds/templates/mars-camp.json');
type Thing = { name: string };

test('Camp gives the lectern a writing surface and leaves room beside both drawing supplies', () => {
  const dir = mkdtempSync(join(tmpdir(), 'camp-lectern-'));
  try {
    const out = join(dir, 'facts.json');
    execFileSync(process.execPath, [join(root, 'v2/tools/import-eden/export/export.ts'), '--template', camp, '--map', join(root, 'content/worlds/mars/map.json'), '--out', out]);
    const facts = read(out);
    const fixture = facts.things.find((t: Thing) => t.name === 'class-lectern');
    const kind = facts.kinds.find((k: { ref: string }) => k.ref === fixture.ref);
    const definition = (ref: string) => JSON.parse(facts.ground.defs.find((d: { ref: string }) => d.ref === ref).body);
    const entry = (file: string) => read(join(root, 'content/kinds', file + '.json'));
    const lectern = entry('signage/camp_lectern'), podium = entry('signage/podium');
    assert.equal(kind.name, lectern.kind);
    assert.deepEqual(lectern.forms, podium.forms);
    assert.deepEqual(lectern.points.behind, podium.points.behind);
    assert.deepEqual(fixture.slots.map((s: { id: string }) => s.id), ['speaker']);
    const board = definition(fixture.ref).make.args.shapes.find((s: { tint: string }) => s.tint === 'top');
    const [top] = lectern.geometry.tops;
    assert.equal(board.pitch ?? 0, 0);
    const mm = (v: number) => Math.round(v * 1000);
    assert.deepEqual(top, { top_mm: mm(board.at[1] + board.size[1] / 2),
      size_mm: [mm(board.size[0]), mm(board.size[2])], at_mm: [mm(board.at[0]), mm(board.at[2])] });
    assert.deepEqual(lectern.points.top.at_mm, [top.at_mm[0], top.top_mm, top.at_mm[1]]);
    const tool = facts.things.find((t: Thing) => t.name === 'sketch-pencil');
    const paperPad = facts.things.find((t: Thing) => t.name === 'sketch-pad');
    assert.equal(tool.ref, 'mars-pencil@2');
    assert.equal(tool.entry, 'mars:drawing_pencil');
    assert.equal(paperPad.entry, 'mars:sketch_pad');
    assert.equal(tool.parent, paperPad.parent);
    assert.equal(tool.slot.id, 'top');
    assert.equal(paperPad.slot.id, 'top');
    const pencil = definition(tool.ref).make.args.shapes[0];
    assert.equal(pencil.kind, 'cyl');
    assert.equal(pencil.pitch ?? 0, 0);
    assert.ok(Math.abs(pencil.roll - Math.PI / 2) < 1e-6);
    const dimensions = (file: string) => {
      const [x, , z] = entry('art/' + file).geometry.bounds_mm;
      return [x, z];
    };
    const pad = dimensions('sketch_pad'), pen = dimensions('drawing_pencil');
    assert.deepEqual([mm(pencil.r * 2), ...pen], [8, mm(pencil.h), Math.max(50, mm(pencil.r * 2))]);
    const paper = definition(paperPad.ref).make.args.shapes[0];
    assert.deepEqual(pad, [mm(paper.size[0]), mm(paper.size[2])]);
    // Space on the top with the first thing centred, in either order. Native placement also checks reach and the
    // discrete set of candidate points. This only checks that the authored dimensions allow a clear position.
    for (const [a, b] of [[pad, pen], [pen, pad]]) {
      for (const first of [a, [...a].reverse()]) for (const second of [b, [...b].reverse()]) {
        assert.ok(first.every((n, k) => Math.max(n, second[k]) <= top.size_mm[k]));
        assert.ok(first.some((n, k) => n + 2 * second[k] <= top.size_mm[k]));
      }
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
