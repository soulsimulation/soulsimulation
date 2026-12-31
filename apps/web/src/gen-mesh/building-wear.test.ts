// The wear a world names for houses that have none of their own (#11531), drawn on the page of such a world.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GENERATORS, type Value } from '@souls/generators';
import { CORE_KIT, WorldModel, type Entity } from '@souls/world-compiler';
import type { MeshCtx } from './registry.ts';
Object.assign(globalThis, { window: { __simConfig: { worldId: 'mars-2027-1' } } });
const { meshFor } = await import('./registry.ts'), { MaterialLib } = await import('./materials.ts'), { houseWear } = await import('../rendering/look/first-names.ts'), { pageWorldId } = await import('../start/inline-config.ts'); await import('./building.mesh.ts');
delete (globalThis as { window?: unknown }).window;

/** What the walls, roof and trim of a house are drawn with, and its colours. */
function house(extra: Record<string, unknown>) {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'b1' }); for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  const def = w.def('core/cottage@1')!, params = { ...Object.fromEntries(Object.entries({ ...GENERATORS['building/1'].params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default])), material: 'plaster', floors: 2, ...extra };
  const g = meshFor(def)!.build({ def, entity: { id: 'b1', def: def.ref, in: { parent: 'world' }, by: 'b1', born: 0, v: 1, params } as Entity, params, args: def.make.kind === 'gen' ? def.make.args ?? {} : {}, baked: w.bake(def, params as Record<string, Value>, 7), model: w, materials: new MaterialLib(), tint: (_k: string, f: string) => f } as unknown as MeshCtx)!;
  const wear = new Set<number>(), trim = new Set<string>(), colours: number[] = []; let text = '';
  g.traverse((o) => { const m = o as THREE.Mesh; if (!m.isMesh || !/ (wall|roof|trim|floor)$/.test(m.name)) return; const mat = m.material as THREE.Material; colours.push(...m.geometry.attributes.color.array); if (/ trim$/.test(m.name)) trim.add(mat.name);
    if (!/^building (wall|roof)/.test(mat.name)) return; const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} as Record<string, { value: THREE.Vector4 }> }; mat.onBeforeCompile(shader as never, null as never); wear.add(+shader.uniforms.edenStyle.value.w.toFixed(3)); text = shader.fragmentShader; });
  return { wear: [...wear], finished: trim.has('building trim'), colours, text };
}

test('a house without a wear of its own is drawn with its world\'s, in its own colours; its own word wins, 0 too', () => {
  assert.equal(pageWorldId, 'mars-2027-1');
  const plain = house({}), kept = house({ wear: 0 }), worn = house({ wear: 0.5 });
  assert.deepEqual([plain.wear, plain.finished], [[0.3], false], 'as houses were drawn before'); assert.deepEqual([kept.wear, kept.finished], [[0], true], 'kept up: it says so'); assert.deepEqual([worn.wear, worn.finished], [[0.3], false], 'more is drawn alike');
  assert.deepEqual(plain.colours, kept.colours, 'the world\'s word fades no colour'); assert.notDeepEqual(plain.colours, worn.colours, 'its own does');
  assert.equal(plain.text, kept.text, 'one program for both');
  assert.deepEqual([houseWear(undefined, 'eden-2026-1'), houseWear(undefined, null), houseWear(0, 'mars-2027-1'), houseWear(0.7, 'mars-2027-1'), houseWear(undefined, 'mars-2027-1')], [0, 0, 0, 0.7, 0.3]);
});
test('from .3 on the walls have the formulas they had before', () => {
  const { text } = house({}); for (const old of ['edenAged=soil=smoothstep(0.,.29,edenStyle.w)', 'old=mix(mortar,paint*(.8+.3*v),m)', 'old=mix(mortar*.9,paint*(.74+.36*v),m)', 'old=pat<3.5?paint*(.66+.42*A.a):paint*(.82+.3*texture2D(edenPatB,q/tile).b)', 'c=mix(c,old,soil)']) assert.ok(text.includes(old), old);
});
