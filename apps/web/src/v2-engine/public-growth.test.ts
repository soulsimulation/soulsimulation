// Exercise the page's actual kit factory and plant geometry without a browser.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { WorldModel, checkFields, type Entity, type StoredDef } from '@souls/world-compiler';
import { Box3, Matrix4, Vector3, type InstancedMesh } from 'three';
import '../gen-mesh/kit.mesh.ts';
import { meshFor } from '../gen-mesh/registry.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { plantGroup } from '../fx/plant-growth.ts';
import { CreatorKinds } from './creator-kinds.ts';
import type { NodeRec } from './source/source.ts';
import { libraryDef, streamSnapshot } from './source/stream-scene.ts';
import { ThingsPast, type PastWindow, type ThenHost } from './things-then.ts';
import { thingState, worldDiff, type LayerLike } from './world-state.ts';

const entry = JSON.parse(readFileSync(new URL('../../../../content/kinds/garden/planter.json', import.meta.url), 'utf8'));
const root: NodeRec = { id: 'root', kind: 'souls:world', parent: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], slot: null, at: null };
const id = 'e_abcd1234';
const palette = { wood: '#8a6040', rim: '#6e4a30', leaf: '#4f7f3a', leaf2: '#5f9142' };
const bed = (fields: NodeRec['fields'] = {}): NodeRec => ({ ...root, id: 'a.1', kind: 'eden:planter_box@1220abcd', parent: root.id,
  def: 'core/planter-box@1', origin: id, fields: { 27: entry.kind, ...fields } });
const world = (n?: NodeRec) => new Map([root, ...(n ? [n] : [])].map(r => [r.id, r]));

function scene(seed = bed()) {
  const initial = streamSnapshot([root, seed], 'growth');
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'growth' });
  for (const d of initial.defs) model.defs.set(d.ref, d);
  for (const e of initial.entities) model.entities.set(e.id, e);
  const layer = { model, seq: 1 } as unknown as LayerLike;
  const kinds = new CreatorKinds();
  const send = (n: NodeRec) => {
    kinds.apply([root, n], []);
    const diff = kinds.next(layer, 1);
    if (diff) {
      layer.seq = diff.seq;
      for (const d of diff.diff.defs as StoredDef[]) model.defs.set(d.ref, d);
      for (const e of diff.diff.upserts as Entity[]) model.entities.set(e.id, e);
    }
    assert.equal(kinds.next(layer, 2), null, 'a settled picture needs no further update');
    return model.entities.get(id)!;
  };
  return { layer, model, kinds, send };
}

function draw(model: WorldModel, entity: Entity, preview = false) {
  const def = model.resolvedDef(entity.def)!;
  assert.ok(def.make.kind === 'gen');
  const object = meshFor(def)!.build({ entity, model, def, params: entity.params ?? {}, preview, materials: new MaterialLib(),
    baked: model.bake(def, entity.params ?? {}, 0), args: def.make.args ?? {}, tint: (key, fallback) => def.palette?.[key ?? ''] ?? fallback });
  assert.ok(object);
  const roles = new Map<string, boolean>();
  object.traverse(o => { if (o.userData.role) roles.set(o.userData.role, o.visible); });
  return { object, roles, growth: object.userData.lookGrowth as number | undefined };
}

test('a borrowed growth table replaces static blossoms and draws each stage, including the omitted default', () => {
  const { model, kinds, send } = scene();
  const original = send(bed());
  assert.equal(original.def, 'core-planter-box@1');
  kinds.addFollows({ [entry.kind]: entry });
  const first = send(bed());
  assert.deepEqual(first.state, { stage: 'bare', tray: 1, weeds: true, compost: 0 });
  assert.deepEqual(first.p, original.p);
  assert.notEqual(first.def, original.def);
  assert.equal(draw(model, first).growth, undefined);
  const count = (m: InstancedMesh) => {
    const matrix = new Matrix4();
    let n = 0;
    for (let i = 0; i < m.count; i++) { m.getMatrixAt(i, matrix); if (matrix.determinant() !== 0) n++; }
    return n;
  };
  for (const [index, stage] of ['seed', 'sprout', 'leafy', 'flowering', 'fruiting'].entries()) {
    const e = send(bed({ 29: 'eden:' + stage, 32: 0, 33: 0, 34: 1, 28: { value: 1, per_s: -1, set_us: 0 } }));
    assert.equal(e.def, first.def);
    const { roles, growth, object } = draw(model, e);
    assert.equal(growth, index * 1000);
    assert.deepEqual([roles.get('lid'), roles.get('blade'), roles.get('flip')], [false, false, true]);
    assert.equal(object.userData.lookWilt, undefined, 'no stale timed water');
    const mesh = plantGroup(1, { g: growth / 1000, w: 0, m: 1 }).userData.meshes;
    assert.equal(count(mesh.mound) > 0, index === 0);
    assert.equal(count(mesh.stem) > 0, index >= 1);
    assert.equal(count(mesh.petal) > 0, index >= 3);
    assert.equal(count(mesh.fruit) > 0, index === 4);
  }
  assert.deepEqual(send(bed({ 29: 123 })).state, first.state, 'invalid observation clears the prior stage');
  assert.deepEqual(send(bed({ 29: 'eden:unknown' })).state, first.state);
  send(bed({ 29: 'eden:flowering', 33: 0 }));
  assert.deepEqual(send(bed()).state, first.state, 'omitted values reset every role');
  assert.equal(draw(model, send(bed({ 29: 'eden:bare' }))).growth, undefined);
  assert.equal(send({ ...bed(), fields: {} }).def, original.def, 'no longer borrowing the entry');
});

test('replay uses the same shape for past growth, removed beds and omitted defaults, respecting visibility', () => {
  function rewind(then: NodeRec, now?: NodeRec, late = false, frozen = false) {
    const { model, kinds, send } = scene();
    if (!late) kinds.addFollows({ [entry.kind]: entry });
    if (now) { if (!frozen) send(now); }
    else model.entities.delete(id);
    const host: ThenHost = { worldNow: () => model, near: () => true, draws: key => model.entities.has(key),
      pictureThen: ({ e, defs }) => {
        for (const d of defs) model.defs.set(d.ref, d);
        return { object: draw(model, e, true).object, dispose() {} };
      } };
    const from = { changes: [], parts: { recorded: { *nodesAt() { yield root; yield then; }, hasSamples: () => false } } } as unknown as PastWindow;
    const past = new ThingsPast(() => world(now), () => kinds);
    if (late) {
      const initial = past.at(1, host, from, {}, {}, () => 0)[id + '@then'];
      assert.equal(initial.made?.object.userData.lookGrowth, undefined);
      kinds.addFollows({ [entry.kind]: entry });
    }
    const picture = past.at(1, host, from, {}, {}, () => 600)[id + '@then'];
    assert.deepEqual(past.at(null, host, null), {});
    return picture;
  }
  // A seek may pause scene updates before the stream's first projection is drawn.
  assert.equal(rewind(bed(), bed(), false, true)?.e?.state?.stage, 'bare', 'a cold seek must rebuild the static bed');
  assert.equal(rewind(bed({ 29: 'eden:sprout' }), bed({ 29: 'eden:bare' }), false, true).made?.object.userData.lookGrowth, 1000);
  assert.equal(rewind(bed({ 29: 'eden:fruiting' }), bed(), false, true).made?.object.userData.lookGrowth, undefined, 'today withholds the stage');
  const early = rewind(bed(), bed({ 29: 'eden:flowering' }));
  assert.equal(early.e?.state?.stage, 'bare');
  assert.equal(early.made?.object.userData.lookGrowth, undefined);
  const later = rewind(bed({ 29: 'eden:sprout' }), bed({ 29: 'eden:bare' }));
  assert.equal(later.made?.object.userData.lookGrowth, 1000);
  assert.equal(rewind(bed({ 29: 'eden:fruiting' })).made?.object.userData.lookGrowth, 4000);
  assert.equal(rewind(bed({ 29: 'eden:fruiting' }), undefined, true).made?.object.userData.lookGrowth, 4000, 'late entry replaces a cached static picture');
  assert.equal(rewind(bed({ 29: 'eden:fruiting' }), bed()), undefined, 'a field withheld today stays withheld');
});

test('a growth fallback leaves other models, unknown entries and nonpublic state alone', () => {
  const { model, kinds, send } = scene();
  const base = model.resolvedDef('core-planter-box@1')!;
  for (const rule of ['owner', undefined]) {
    const copy = structuredClone(entry);
    copy.state.stage.audience = { rule };
    kinds.addFollows({ [entry.kind]: copy });
    assert.equal(send(bed({ 29: 'eden:flowering' })).def, base.ref);
  }
  kinds.addFollows({ [entry.kind]: entry });
  assert.equal(send(bed({ 33: 0 })).state?.weeds, false);
  const copy = structuredClone(entry);
  copy.state.weeds.audience.rule = 'owner';
  kinds.addFollows({ [entry.kind]: copy });
  assert.equal(send(bed({ 33: 0 })).state?.weeds, undefined, 'no old value when a public row is withdrawn');
  assert.equal(send(bed({ 27: 'unknown:entry' })).def, base.ref);
  assert.equal(send(bed({ 27: 123 })).def, base.ref);
  assert.equal(kinds.growthOf(bed(), undefined), undefined);
  // A real imported point repeats its default palette as params.
  assert.ok(kinds.growthOf(bed(), base, palette));
  assert.equal(kinds.growthOf(bed(), base, { ...palette, leaf: '#000000' }), undefined);
  assert.equal(kinds.growthOf(bed(), base, { ...palette, height: 3 }), undefined);
  assert.equal(kinds.growthOf(bed(), { ...base, hash: 'other' }), undefined);
  assert.equal(kinds.growthOf(bed(), base, { wood: '#ff0000' }), undefined);
  assert.equal(kinds.growthOf(bed(), libraryDef('eden:garden_planter')), undefined);
  assert.equal(kinds.growthOf(bed(), libraryDef('eden:garden_bed')), undefined);
  assert.equal(kinds.growthOf({ ...bed(), outline: [[0, 0], [1, 1], [0, 1]] }, base), undefined);
  const projected = send(bed({ 29: 'eden:sprout', 33: 0 }));
  assert.equal(projected.state?.weeds, undefined);
  assert.equal(kinds.stateOf(bed({ 33: 1 }), projected, () => base).weeds, undefined);
  kinds.addFollows({});
  assert.equal(send(bed()).def, base.ref);
});

test('alternate public entry, field and enum names agree with the world layer and recorded palette', () => {
  const copy = structuredClone(entry);
  copy.kind = 'test:seedlings';
  copy.state = { phase: { ...copy.state.stage, n: 37, values: ['empty', 'bloom'], default: 'empty' } };
  copy.looks.table = [{ do: 'grow', part: 'fill', field: 'phase', at: { bloom: 3000 } }];
  const n = { ...bed({ 27: copy.kind, 37: 'test:bloom@1220abcdef' }), params: palette };
  const { layer, model, kinds, send } = scene(n);
  kinds.addFollows({ [copy.kind]: copy });
  const e = send(n), state = thingState(n, { [copy.kind]: { phase: [37, 'enum', 'empty', ['empty', 'bloom']] } })!;
  assert.deepEqual(e.state, { phase: 'bloom' });
  assert.deepEqual(e.params, palette);
  assert.equal(draw(model, e).growth, 3000);
  assert.equal(worldDiff(layer, new Map([[id, state]]), null, 2), null);
});

test('a later custom host must not be replaced through a stale reference to the stock model', () => {
  const { model, kinds, send } = scene();
  const original = send(bed());
  const custom = { ...model.resolvedDef(original.def)!, ref: 'custom-bed@1', hash: 'other' };
  model.defs.set(custom.ref, custom);
  kinds.addFollows({ [entry.kind]: entry });
  send(bed());
  model.entities.set(id, { ...original, def: custom.ref });
  assert.equal(send(bed({ 29: 'eden:sprout' })).def, custom.ref);
});

test('a newly declared, different source or conflicting public sources cannot be replaced by the library fallback', () => {
  const { kinds, send } = scene();
  const original = send(bed()), ref = bed().def!;
  kinds.addFollows({ [entry.kind]: entry });
  send(bed());
  const source = (id: string, hex: string): NodeRec => ({ ...root, id, defBodies: [[ref, JSON.stringify({ ref, hash: hex.repeat(64) })]] });
  kinds.apply([source('one', 'a')], []);
  assert.equal(send(bed()).def, original.def);
  kinds.apply([source('two', 'b')], []);
  assert.equal(send(bed()).def, original.def);
});

test('replay preserves a historical custom palette and drops a stale growth picture when the entry is withdrawn', () => {
  const { model, kinds, send } = scene(), now = bed({ 29: 'eden:flowering' });
  const original = send(now);
  kinds.addFollows({ [entry.kind]: entry });
  send(now);
  const host: ThenHost = { worldNow: () => model, near: () => true, draws: () => true,
    pictureThen: ({ e, defs }) => {
      for (const d of defs) model.defs.set(d.ref, d);
      return { object: draw(model, e, true).object, dispose() {} };
    } };
  let then = { ...now, params: { ...palette, leaf: '#008800' } } as NodeRec;
  const from = { changes: [], parts: { recorded: { *nodesAt() { yield root; yield then; }, hasSamples: () => false } } } as unknown as PastWindow;
  const past = new ThingsPast(() => world(now), () => kinds);
  const picture = (ms: number) => past.at(1, host, from, {}, {}, () => ms)[id + '@then']?.e;
  assert.deepEqual(picture(0)?.params, then.params);
  then = bed({ 29: 'eden:fruiting' });
  assert.equal(picture(600)?.state?.stage, 'fruiting');
  const copy = structuredClone(entry);
  copy.state.stage.audience = { rule: 'owner' };
  kinds.addFollows({ [entry.kind]: copy });
  assert.equal(picture(1200)?.def, original.def, 'today’s layer is frozen on the public growth picture');
  past.at(null, host, null);
});

test('the scene kit fits the imported collider and keeps plant roots, supports and contact points aligned', () => {
  const n = { ...bed(), params: palette, pos: [68000, 0, 34100], scale: 1_000_000 } as NodeRec;
  const { model, kinds, send } = scene(n);
  const old = send(n), host = model.resolvedDef(old.def)!;
  assert.deepEqual(checkFields(host.params, undefined, true), { ok: true, values: palette });
  const collider = model.bake(host, palette, 0).colliders[0];
  kinds.addFollows({ [entry.kind]: entry });
  const e = send(n);
  assert.notEqual(e.def, old.def);
  assert.deepEqual([e.id, e.p, e.s, e.r, e.in], [old.id, old.p, old.s, old.r, old.in]);
  const picture = draw(model, e).object;
  const bounds = new Box3().setFromObject(picture, true);
  const size = bounds.getSize(new Vector3());
  assert.ok(Math.abs(bounds.min.y) < 0.001);
  for (const [axis, span] of [size.x, size.z].entries()) {
    const gap = collider.half[axis] - span / 2;
    assert.ok(gap >= -0.001 && gap < 0.04, 'supports end within 40 mm of the physical footprint');
  }
  const soil = new Box3();
  picture.traverse(o => { if (o.userData.role === 'fill') soil.expandByObject(o, true); });
  const y = entry.points.soil.at_mm[1] / 1000;
  assert.ok(Math.abs(soil.max.y - y) < 0.003, 'contact point within 3 mm of drawn soil');
  // Known and left as it is (#11687): the box is solid up to the height of the scene's own model, 115 mm above the soil
  // that is drawn and 125 mm above its wooden rim. No more than that.
  assert.ok(collider.y1 - soil.max.y < 0.12, 'the solid ends less than 120 mm above the drawn soil');
  assert.ok(entry.points.stand.at_mm[2] / 1000 > collider.half[1]);
  const out = entry.slots.out.at_mm;
  assert.ok(out[0] / 1000 < bounds.max.x && out[1] / 1000 === y);
  const stems = plantGroup(1, { g: 1, w: 0, m: 1 }).userData.meshes.stem;
  let roots = 0;
  for (let i = 0; i < stems.count; i++) {
    const m = new Matrix4();
    stems.getMatrixAt(i, m);
    if (!m.determinant()) continue;
    const at = new Vector3().setFromMatrixPosition(m);
    assert.ok(Math.abs(at.y - y) < 0.001 && Math.abs(at.x) < soil.max.x && Math.abs(at.z) < soil.max.z, 'each sprout starts at soil height');
    roots++;
  }
  assert.ok(roots);
});

test('no projection on shared beds, smaller point hosts, authored supports or functional kits', () => {
  const { kinds, send } = scene();
  const base = send(bed()).def;
  kinds.addFollows({ [entry.kind]: entry });
  const scaled = (x: number) => {
    const copy = structuredClone(entry);
    copy.geometry.bounds_mm[0] = x;
    kinds.addFollows({ [entry.kind]: copy });
  };
  scaled(6000);
  assert.equal(send(bed()).def, base);
  kinds.addFollows({ [entry.kind]: entry });
  assert.equal(send({ ...bed(), surfaces: [[600, [[0, 0], [1, 0], [0, 1]]]] }).def, base);
  for (const kind of ['eden:flower_pot', 'eden:garden_bed', 'eden:garden_planter']) {
    const def = libraryDef(kind)!;
    const seed = { ...bed(), kind, def: def.ref };
    const other = scene(seed);
    other.kinds.addFollows({ [entry.kind]: entry });
    assert.equal(other.send(seed).def, def.ref);
  }
});
