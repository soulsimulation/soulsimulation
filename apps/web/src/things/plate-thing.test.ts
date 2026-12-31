import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { plateAt, underBetween, underOf, type Under } from './plate-thing.ts';

type Point = { role?: string; at_mm: number[]; hand_offsets_mm?: number[][] };
const entry = (file: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${file}`, import.meta.url), 'utf8')) as { points: Record<string, Point>; looks: { shape: { shapes: { size: number[]; at: number[] }[] } } };
const near = (a: readonly number[], b: readonly number[], off = 1e-6) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) <= off, `${a} is not ${b}`));

test('a hand on the edge of a flat sheet has room for its palm a hand in from there, on either face', () => {
  const { points, looks } = entry('construction/plywood_sheet.json'), [w, h, d] = looks.shape.shapes[0].size;
  for (const [name, p] of Object.entries(points).filter(([, p]) => p.role === 'grip' || p.role === 'hand_over')) {
    const on = plateAt(looks.shape.shapes, p.at_mm); assert.ok(on, name);
    assert.equal(on.half, h / 2); near(on.out, [0, 1, 0]);
    assert.ok(Math.abs(on.at[0]) <= w / 2 - 90 && Math.abs(on.at[2]) <= d / 2 - 90, `${name} at ${on.at}`);
    assert.ok(Math.hypot(on.at[0] - p.at_mm[0], on.at[2] - p.at_mm[2]) < 92, `${name} stays where it is along the edge`);
  }
});

test('what a hand closes round, and what is thick, is no flat piece: a beam, a rail, a stud, a frame, a crate, a box of any size', () => {
  for (const file of ['construction/rack_beam.json', 'carpentry/timber_rail.json', 'construction/two_by_four.json', 'construction/rack_upright.json', 'construction/pallet_crates.json']) {
    const { points, looks } = entry(file);
    for (const [name, p] of Object.entries(points).filter(([, p]) => p.role === 'grip')) assert.equal(plateAt(looks.shape.shapes, p.at_mm), null, `${file} ${name}`);
  }
  assert.equal(plateAt([{ kind: 'box', at: [0, 300, 0], size: [600, 600, 600] }], [300, 300, 0]), null);
  assert.equal(plateAt(undefined, [0, 0, 0]), null);
});

test('nothing is said where the hand is off the piece, or where another piece lies under it', () => {
  const top = { kind: 'box', at: [0, 700, 0], size: [1600, 40, 800] };
  assert.ok(plateAt([top], [-800, 700, 0]));
  assert.equal(plateAt([top], [-850, 700, 0]), null);
  assert.equal(plateAt([top, { kind: 'box', at: [-700, 640, 0], size: [60, 80, 700] }], [-800, 700, 0]), null);
});

test('the underside is the face that looks down, however the thing is turned; between two loads it goes from one to the other', () => {
  const plate = plateAt([{ kind: 'box', at: [0, 9, 0], size: [1800, 18, 1200] }], [900, 9, 0])!;
  near(underOf(plate, (p) => p.map((v) => v / 1000)).at, [.81, 0, 0]);
  const over = underOf(plate, ([x, y, z]) => [x / 1000, 3 - y / 1000, -z / 1000]); // upside down
  near(over.at, [.81, 2.982, 0]); near(over.down, [0, -1, 0]);
  const a: Under = { at: [0, 0, 0], down: [0, -1, 0], k: 1 }, b: Under = { at: [1, 0, 0], down: [0, -1, 0], k: 1 };
  near(underBetween(a, b, .25)!.at, [.25, 0, 0]); assert.equal(underBetween(a, null, .25)!.k, .75); assert.equal(underBetween(null, b, .25)!.k, .25); assert.equal(underBetween(null, null, .5), null);
});
