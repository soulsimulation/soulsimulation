// Where two parts are joined end to face, the end reaches the face (#8550): no gap a viewer sees, and no part inside the
// one that bears it. Read from the entries alone, for every plan of the library and for the rows a creator generates:
// a part's material (its solids, else its bounds), the boxes it is drawn with, and the two joint points the join names.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as P from './plan.mjs';

const kinds = P.libraryKinds();
const spin = ([x, y, z], mdeg = 0) => {
  const a = mdeg / 180000 * Math.PI, [c, s] = [Math.cos(a), Math.sin(a)];
  return [x * c + z * s, y, z * c - x * s];
};
/** A box `[low, high]` of a part's own frame, as it lies in the plan with the part in `slot`. */
const placed = (slot, [lo, hi]) => {
  const corners = [0, 1, 2, 3, 4, 5, 6, 7].map(n => spin([0, 1, 2].map(i => (n >> i & 1 ? hi : lo)[i]), slot.turn_mdeg));
  return [Math.min, Math.max].map(f => [0, 1, 2].map(i => f(...corners.map(c => c[i])) + slot.at_mm[i]));
};
const material = ({geometry: {bounds_mm: [x, y, z], solids_mm}}) => solids_mm
  ? solids_mm.map(([cx, cz, hx, hz, , lo, hi]) => [[cx - hx, lo, cz - hz], [cx + hx, hi, cz + hz]])
  : [[[-x / 2, 0, -z / 2], [x / 2, y, z / 2]]];
const drawn = e => e.looks.shape.shapes.filter(p => p.kind === 'box')
  .map(({at, size}) => [at.map((v, i) => v - size[i] / 2), at.map((v, i) => v + size[i] / 2)]);
/** How far apart two boxes are, mm: 0 as they touch, less as one is inside the other. */
const apart = (a, b) => Math.max(...[0, 1, 2].map(i => Math.max(a[0][i] - b[1][i], b[0][i] - a[1][i])));

/** Each join of `plan` that names both its points: how far apart the materials, the drawn boxes and the points are. */
function joins(plan, all = kinds) {
  return Object.entries(plan.slots).flatMap(([name, slot]) => (slot.joins ?? []).filter(j => j.own && j.its).map(j => {
    const to = plan.slots[j.to], [part, other] = [all.get(slot.kinds[0]), all.get(to.kinds[0])];
    const least = boxes => Math.min(...boxes(part).flatMap(a => boxes(other).map(b => apart(placed(slot, a), placed(to, b)))));
    const at = (s, e, point) => spin(e.points[point].at_mm, s.turn_mdeg).map((v, i) => v + s.at_mm[i]);
    const [own, its] = [at(slot, part, j.own), at(to, other, j.its)];
    return {join: `${plan.kind} ${name} to ${j.to}`, material: least(material), drawn: least(drawn), points: own.map((v, i) => v - its[i])};
  }));
}
const near = (n, want, what) => assert.ok(Math.abs(n - want) < 1e-6, `${what}: ${n} mm, not ${want}`);
const plans = [...kinds.values()].filter(e => Object.values(e.slots ?? {}).some(s => s.joins?.some(j => j.own && j.its)));
/** Plans whose joined part rests on top of what bears it, its end past the bearer's face: only its height meets. */
const ON_TOP = new Set(['mars:shade_site']);

test('#8550: in every plan a joined end meets the face that bears it, drawn and solid, at the two points the join names', () => {
  assert.ok(plans.length >= 6 && plans.some(p => ON_TOP.has(p.kind)), plans.map(p => p.kind).join(' '));
  const rows = [1, 2, 3, 6].flatMap(bays => [undefined, null].map(stair => P.deckRow({bays, kinds, ...stair === null && {stair}})));
  let ends = 0;
  for (const plan of [...plans, ...rows]) for (const j of joins(plan)) {
    near(j.drawn, 0, `${j.join}, drawn`);
    near(j.points[1], 0, `${j.join}, the points' heights`);
    if (ON_TOP.has(plan.kind)) continue;
    near(j.material, 0, `${j.join}, material`);
    j.points.forEach((v, i) => near(v, 0, `${j.join}, the points' ${'xyz'[i]}`));
    ends += 1;
  }
  assert.ok(ends > 100, `${ends} ends measured`);
});

test('#8550: a part half a millimetre short at each end is measured as a gap, and one that much long as inside', () => {
  const plan = kinds.get('mars:deck_single'), beam = kinds.get('mars:deck_beam');
  for (const by of [-0.5, 0.5]) {
    const other = structuredClone(beam);
    other.geometry.bounds_mm[2] += 2 * by;
    const all = new Map(kinds).set('mars:deck_beam', other);
    const got = joins(plan, all);
    assert.equal(got.length, 8);
    for (const j of got) near(j.material, -by, j.join);
  }
});
