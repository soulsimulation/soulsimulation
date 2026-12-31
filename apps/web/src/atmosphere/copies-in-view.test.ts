// The look draws the copies near the view by a second mesh beside their lot (rendering/look/in-view.ts). To the atmosphere they are the same flowers:
// butterflies and fireflies choose their places by the list of them, and would jump whenever the camera has turned.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import ts from 'typescript';
import * as THREE from 'three';
import { InView } from '../rendering/look/in-view.ts';

const transform = new Set(['../light/world-env.ts', '../ground/WorldGeometry.ts'].map((path) => new URL(path, import.meta.url).href));
const hooks = registerHooks({ load(url, context, next) {
  if (!transform.has(url)) return next(url, context);
  return { format: 'module', shortCircuit: true, source: ts.transpileModule(readFileSync(new URL(url), 'utf8'), { compilerOptions: { target: ts.ScriptTarget.ESNext, module: ts.ModuleKind.ESNext } }).outputText };
} });
(globalThis as unknown as { location?: URL }).location ??= new URL('http://offline.invalid/w/fixture');
const { Daylight } = await import('../ground/WorldGeometry.ts');
const { createWorldAtmosphere } = await import('../light/WorldAtmosphere.ts');
hooks.deregister();

/** 400 flowers and 400 tufts of grass round the camera. What the atmosphere finds of them, scan by scan, while the camera turns. */
function found(second: boolean) {
  const scene = new THREE.Scene(), light = new Daylight(scene), atm = createWorldAtmosphere(scene), camera = new THREE.PerspectiveCamera(45, 16 / 9, 0.1, 2000), group = new THREE.Group(), view = new InView(), out: string[] = []; group.name = 'vegetation'; scene.add(group);
  for (const name of ['flower petals', 'meadow grass']) { const lot = new THREE.InstancedMesh(new THREE.SphereGeometry(0.2, 16, 12), new THREE.MeshStandardMaterial(), 400); lot.name = name; for (let i = 0; i < 400; i++) lot.setMatrixAt(i, new THREE.Matrix4().setPosition(Math.sin(i) * (5 + i / 10), 0, Math.cos(i) * (5 + i / 10))); group.add(lot); }
  const renderer = { info: { render: { calls: 0 } } } as unknown as THREE.WebGLRenderer;
  for (let i = 0; i < 160; i++) {
    camera.rotation.y = i * 0.11; camera.updateMatrixWorld(true); scene.updateMatrixWorld(true);
    if (second) { view.frame(scene, camera, [group]); for (const lot of group.children as THREE.InstancedMesh[]) { lot.onBeforeRender(renderer, scene, camera, lot.geometry, lot.material as THREE.Material, null!); renderer.info.render.calls++; lot.onAfterRender(renderer, scene, camera, lot.geometry, lot.material as THREE.Material, null!); } }
    const clock = new Date(Date.parse('2026-06-24T12:00:00Z') + i * 500).toISOString().slice(0, 19); light.update(clock); atm.update({ seconds: i / 2, dt: 0.5, clock, daylight: light.daylight, camera, eden: true, profile: 'world', reducedMotion: false, weather: null });
    const { flowers, meadow } = atm.inspect() as unknown as { flowers: number; meadow: number }; const now = `${flowers} ${meadow}`; if (out.at(-1) !== now) out.push(now);
  }
  if (second) assert.ok(view.group.children.length === 2 && view.stats.near > 0 && view.stats.near < 800, 'the second meshes stand');
  return out;
}
test('the same flowers and low plants are found with and without the second meshes, before and after the camera has turned', () => {
  const without = found(false); assert.ok(without.length >= 1 && /^[1-9]\d* [1-9]\d*$/.test(without.at(-1)!), without.join()); assert.deepEqual(found(true), without);
});
