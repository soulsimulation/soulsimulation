// #11679: a thing of the library shows its state on the page: every kind of content/kinds, drawn by the page's own builders.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import * as THREE from 'three';
import { coreLibrary, WorldModel, type StoredDef } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from '../../gen-mesh/registry.ts';
import '../../gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../../gen-mesh/materials.ts';
import { drawnState } from '../world-state.ts';
import { libraryDefs, shownLibrary } from './stream-scene.ts';
import { partsOf, type ShownParts } from './shown-parts.ts';

type Field = { type: string; values?: string[]; default?: unknown; min?: number; max?: number };
type Entry = { kind: string; owner: string; state?: Record<string, Field> } & Record<string, unknown>;
const dir = new URL('../../../../../content/kinds/', import.meta.url);
const entries = readdirSync(dir).flatMap((f) => readdirSync(new URL(`${f}/`, dir)).filter((j) => j.endsWith('.json')).map((j) => JSON.parse(readFileSync(new URL(`${f}/${j}`, dir), 'utf8')) as Entry)).filter((e) => e.owner === 'thing');
const parts: Record<string, ShownParts> = {}, of = new Map<string, Entry>(), not = new Map<string, Set<string>>();
for (const e of entries) for (const d of libraryDefs(e.kind)) {
  const p = partsOf(d, e);
  if (typeof p === 'string') (not.get(p) ?? not.set(p, new Set()).get(p)!).add(e.kind); else { parts[d.ref] = p; of.set(d.ref, e); }
}
const core = coreLibrary(), lib = shownLibrary(core, parts), model = new WorldModel({ constants: { ground: 'land' }, seed: 'shown' } as never), materials = new MaterialLib(); model.library = core;

/** What is seen of the thing in this state: each mesh in sight, where it is, its points and its colours. */
function seen(def: StoredDef, state: Record<string, unknown>): string[] {
  const args = (def.make as { args?: Record<string, unknown> }).args ?? {}, params = Object.fromEntries(Object.entries(def.params).map(([k, v]) => [k, v.default]));
  const root = meshFor(def)!.build({ def, entity: { id: 'thing', def: def.ref, p: [0, 0, 0], state: drawnState(state as never, def) }, preview: true, params, args, baked: model.bake(def, {}, 0), model, materials, tint: (k: string | undefined, f: string) => def.palette?.[k ?? ''] ?? f } as unknown as MeshCtx)!;
  root.updateMatrixWorld(true); const out: string[] = [];
  root.traverse((o) => { const m = o as THREE.Mesh; if (!m.isMesh) return; for (let q: THREE.Object3D | null = o; q; q = q.parent) if (!q.visible) return;
    const at = m.geometry.attributes.position, colour = (Array.isArray(m.material) ? m.material : [m.material]).map((x) => { const s = x as THREE.MeshStandardMaterial; return `${s.color?.getHexString()} ${s.emissive?.getHexString()} ${s.emissiveIntensity}`; }).join(), v = new THREE.Vector3();
    for (let i = 0; i < at.count; i++) { v.fromBufferAttribute(at, i).applyMatrix4(m.matrixWorld); out.push(`${v.toArray().map((x) => (Math.round(x * 1000) / 1000 || 0).toFixed(3))} ${m.geometry.attributes.color ? [0, 1, 2].map((k) => m.geometry.attributes.color.getComponent(i, k).toFixed(2)) : ''} ${colour}`); } });
  return out.sort();
}
const at = (f: Field) => f.default ?? (f.type === 'bool' ? false : f.type === 'enum' ? f.values![0] : f.min ?? 0);
const rest = (e: Entry) => Object.fromEntries(Object.entries(e.state ?? {}).filter(([, f]) => ['bool', 'int', 'enum'].includes(f.type)).map(([k, f]) => [k, at(f)]));
/** The values of a field its rows tell apart. */
const values = (f: Field, rows: Record<string, unknown>[]) => f.type === 'bool' ? [false, true] : f.type === 'enum' ? f.values! : [...new Set([f.min ?? 0, ...rows.flatMap((r) => [...((r.range as number[]) ?? []), ...Object.keys((r.at as object) ?? {}).map(Number)])])];

test('a thing of the library whose entry has the same shapes changes with every field its table reads', () => {
  assert.ok(Object.keys(parts).length > 30, 'the library has such things');
  for (const [ref, p] of Object.entries(parts)) {
    const e = of.get(ref)!, was = core.get(ref)!, now = lib.get(ref)!;
    for (const k of new Set(p.rows.map((r) => String(r.field)))) {
      const pictures = values(e.state![k], p.rows.filter((r) => r.field === k)).map((v) => seen(now, { ...rest(e), [k]: v }).join('\n'));
      assert.ok(new Set(pictures).size > 1, `${ref}: ${k} shows`);
    }
    // and nothing else of it is another: its params, tags, components, size and name are the library's
    for (const k of ['ref', 'name', 'form', 'tags', 'params', 'components', 'size', 'slots'] as const) assert.deepEqual(now[k], was[k], `${ref}: ${k}`);
    assert.notEqual(now.hash, was.hash, 'the layer tells the two apart');
  }
});

test('at rest it stands as it did, where its table only turns or slides a part', () => {
  const still: string[] = [];
  for (const [ref, p] of Object.entries(parts)) {
    const e = of.get(ref)!, state = rest(e), told = new Set(p.rows.filter((r) => r.do !== 'rotate' && r.do !== 'slide').map((r) => r.part)), moves = p.rows.some((r) => r.do === 'rotate' || r.do === 'slide');
    if (told.size || p.rows.some((r) => atRest(r, state))) { assert.ok(moves || told.size); continue; }
    const at = (d: StoredDef) => seen(d, state).map((x) => x.split(' ')[0].split(',').map(Number)), was = at(core.get(ref)!), now = at(lib.get(ref)!);
    assert.equal(now.length, was.length, `${ref} at rest`);
    for (const v of now) assert.ok(was.some((w) => w.every((x, i) => Math.abs(x - v[i]) < 0.0021)), `${ref} at rest: a point at ${v}`);
    still.push(ref);
  }
  assert.ok(still.length > 10, String(still));
});
/** Whether a row that moves a part has it away from where the shapes stand while the thing is at rest (a flag not raised). */
function atRest(r: Record<string, unknown>, state: Record<string, unknown>): boolean {
  const v = state[String(r.field)], to = (r.at as Record<string, number> | undefined)?.[String(v)];
  return r.at ? to !== undefined && to !== 0 : true;
}

// Kinds whose entry changes with its state and whose library definition can't take the parts, as the two are made otherwise. They
// are looked at one by one (#11679); a name leaves this list when the page shows its state, and none is added to it.
const OTHERWISE = new Set('balloon barrel bathtub bin bird_table birdbath bookcase bookshelf chess_table crate cup dresser family_car firewood fridge gold_seam_station greenhouse kettle locomotive market_stall office_desk parasol_table picnic_table picture_frame pool_table poster potted_plant record_player sailboat screen shop_counter signup_sheet stove toolbox toy_blocks wardrobe washbasin'
  .split(' ').map((k) => `eden:${k}`));
test('no other thing of the library has a state the page does not show', () => {
  const unseen = new Set([...not.get('looks different at rest') ?? [], ...not.get('not made of shapes') ?? []]);
  assert.deepEqual([...unseen].filter((k) => !OTHERWISE.has(k)).sort(), [], 'a part of these changes by their entry, and the page draws them by a definition that does not know it: give the entry the shapes of that definition');
  assert.deepEqual([...OTHERWISE].filter((k) => !unseen.has(k)).sort(), [], 'these show their state now: take them off the list');
});
