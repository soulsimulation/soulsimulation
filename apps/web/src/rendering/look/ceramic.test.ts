import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { beside } from './ceramic/beside.ts';
import { bends, packed, sliced } from './ceramic/curvature.ts';
import { LookNext, type LookValues } from './index.ts';
import { installNightLighting } from '../../WorldNightLights.ts';

const bend = (g: THREE.BufferGeometry, reach: number) => { const { position } = g.attributes, { index } = g, step = sliced(bends({ vertices: position.count, triangles: (index ?? position).count / 3, corner: (i) => index ? index.getX(i) : i, at: (i, out) => { out[0] = position.getX(i); out[1] = position.getY(i); out[2] = position.getZ(i); } }, [reach])); while (!step(1)); return step.value!; };
const mean = (a: ArrayLike<number>) => Array.from(a).reduce((s, v) => s + v, 0) / a.length;

void test('a ball of radius r bends 1/r everywhere, whatever its triangles and seams; its inside bends the other way', () => {
  for (const [radius, parts] of [[2, 24], [2, 64], [0.5, 32]] as const) {
    const g = new THREE.SphereGeometry(radius, parts, parts / 2), v = bend(g, radius / 4);
    assert.ok(Math.abs(mean(v) * radius - 1) < 0.05, `${mean(v) * radius}`); assert.ok(Math.max(...v) - Math.min(...v) < 0.25 / radius);
    const soup = bend(g.toNonIndexed(), radius / 4); assert.ok(Math.abs(mean(soup) * radius - 1) < 0.05, 'the same with every corner a vertex of its own');
  }
  assert.ok(mean(bend(new THREE.SphereGeometry(2, 32, 16).scale(-1, 1, 1), 0.5)) < -0.45);
});
void test('flat is 0, a box stands out at its edges', () => {
  assert.ok(Math.max(...bend(new THREE.PlaneGeometry(4, 4, 8, 8), 1).map(Math.abs)) < 1e-6);
  const box = new THREE.BoxGeometry(4, 4, 4, 16, 16, 16), v = bend(box, 0.25), { position } = box.attributes;
  for (let i = 0; i < position.count; i++) { const on = [position.getX(i), position.getY(i), position.getZ(i)].filter((c) => Math.abs(c) > 1.99).length, middle = [position.getX(i), position.getY(i), position.getZ(i)].every((c) => Math.abs(c) > 1.99 || Math.abs(c) < 1); if (on >= 2) assert.ok(v[i] > 0.5, `${v[i]}`); else if (middle) assert.ok(Math.abs(v[i]) < 0.05); }
});
void test('water carries rust down from a rim, less with every metre, and never up', () => {
  const box = new THREE.BoxGeometry(6, 4, 6, 30, 20, 30), { position } = box.attributes, step = sliced(bends({ vertices: position.count, triangles: box.index!.count / 3, corner: (i) => box.index!.getX(i), at: (i, out) => { out[0] = position.getX(i); out[1] = position.getY(i); out[2] = position.getZ(i); } }, [0.2], { source: (bend) => bend > 0.5 ? 1 : 0, metres: 0.5 })); while (!step(1));
  const at = (y: number) => { for (let i = 0; i < position.count; i++) if (Math.hypot(position.getX(i), position.getY(i) - y, position.getZ(i) - 3) < 1e-6) return step.value![2 * i + 1]; throw Error('no vertex'); };
  assert.equal(at(2), 1); assert.ok(at(1.4) < at(1.8) && at(1.4) > 0.1); assert.ok(at(-1) < 0.05); assert.ok(at(-1.4) < 0.05, 'a rim below sends nothing up');
});
void test('a large shape is worked out in small pieces: no piece goes through all of it, sorting and writing out included', () => {
  const g = new THREE.TorusKnotGeometry(8, 2, 1500, 19), { position } = g.attributes, corners = g.index!.array, places = g.attributes.position.array;
  // every array the work makes counts what is done to it; what the language does to a whole array in one go counts in full
  const kinds = ['Int8Array', 'Int32Array', 'Uint32Array', 'Float32Array', 'Float64Array'] as const, real = kinds.map((k) => globalThis[k]); let touched = 0;
  const counted = (Kind: Float32ArrayConstructor) => new Proxy(Kind, { construct(_, args) {
    const a = new Kind(...args as [number]); if (typeof args[0] !== 'number') touched += a.length;
    return new Proxy(a, { get(_t, key) { if (key === 'length') return a.length; const v = Reflect.get(a, key); if (typeof v !== 'function') { touched++; return v; } return (...rest: unknown[]) => { touched += a.length; return (v as (...r: unknown[]) => unknown).apply(a, rest); }; }, set(_t, key, value) { touched++; return Reflect.set(a, key, value); } });
  } });
  const pieces: number[] = [];
  try {
    kinds.forEach((k, i) => { Object.assign(globalThis, { [k]: counted(real[i] as unknown as Float32ArrayConstructor) }); });
    const work = packed({ vertices: position.count, triangles: corners.length / 3, corner: (i) => { touched++; return corners[i]; }, at: (i, out) => { out[0] = places[3 * i]; out[1] = places[3 * i + 1]; out[2] = places[3 * i + 2]; } }, [0.05, 0.1], { source: (b) => Math.min(1, Math.max(0, b)), metres: 0.5 });
    for (;;) { touched = 0; const { done } = work.next(); pieces.push(touched); if (done) break; }
  } finally { kinds.forEach((k, i) => { Object.assign(globalThis, { [k]: real[i] }); }); }
  assert.ok(position.count >= 30_000 && pieces.reduce((a, b) => a + b, 0) > 100 * position.count, 'the work was counted');
  assert.ok(Math.max(...pieces) < 0.9 * position.count, `one piece touches ${Math.max(...pieces)} numbers`);
});

const VALUES: LookValues = { ceramic: { of: ['pot'] } };
const run = (tier: 'full' | 'phone', worlds: LookValues) => {
  const scene = new THREE.Scene(), add = (name: string) => { const o = new THREE.Mesh(new THREE.SphereGeometry(1), new THREE.MeshStandardMaterial({ name })); scene.add(o); return o; }, pot = add('pot'), stone = add('stone');
  scene.updateMatrixWorld(true);
  const drawn = [pot, stone].map((object) => ({ object, material: object.material, geometry: object.geometry }));
  const targets: unknown[] = [], renderer = { capabilities: { getMaxAnisotropy: () => 16 }, shadowMap: {}, autoClear: true, getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, setRenderTarget: (t: unknown) => { if (t) targets.push(t); }, render() {}, renderLists: { get: () => ({ opaque: drawn, transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: worlds } });
  look.scan(scene); look.frame({ camera: new THREE.PerspectiveCamera(), light: { setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: null as never, shot: true });
  const text = (m: THREE.Material) => { const { vertexShader, fragmentShader } = THREE.ShaderLib.standard, shader = { vertexShader, fragmentShader, uniforms: {} } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0]; m.onBeforeCompile(shader, renderer); return shader; };
  return { look, pot, stone, targets, text };
};
void test('only what the record names is glazed, on full only, and the shape learns how it bends; off, nothing of it is left', () => {
  installNightLighting();
  for (const [tier, worlds] of [['phone', VALUES], ['full', {}]] as const) { const r = run(tier, worlds); assert.equal(r.targets.length, 0); assert.ok(!r.text(r.pot.material).fragmentShader.includes('uCeramic')); assert.ok(!r.pot.geometry.attributes._curvature); r.look.dispose(); }
  const { look, pot, stone, targets, text } = run('full', VALUES), shader = text(pot.material);
  assert.equal(targets.length, 2); assert.ok(shader.fragmentShader.includes('uCeramicFine') && shader.vertexShader.includes('_curvature'));
  assert.ok(shader.uniforms.uCeramicFine.value && shader.uniforms.uCeramicBroad.value);
  assert.ok(!text(stone.material).fragmentShader.includes('uCeramic')); assert.ok(!stone.geometry.attributes._curvature);
  const a = pot.geometry.attributes._curvature; assert.equal(a.count, pot.geometry.attributes.position.count); assert.ok(Math.abs(a.getX(40) - 1 / 3) < 0.03 && Math.abs(a.getY(40) - 1 / 1.6) < 0.05, `${a.getX(40)} ${a.getY(40)}`);
  look.set(false); assert.ok(!pot.geometry.attributes._curvature); assert.ok(!text(pot.material).fragmentShader.includes('uCeramic')); look.dispose();
});
void test('seals and bars take the record\'s stuff and give the asset\'s back; ceramic is never taken for one', () => {
  installNightLighting();
  const { look, pot, stone, text } = run('full', { ceramic: { of: ['pot'], trim: [{ of: 'stone', colour: '#102030', rough: 0.3, metal: 0.9 }, { of: '*', colour: '#ffffff', rough: 1, metal: 0 }] } });
  assert.equal(stone.material.color.getHexString(), '102030'); assert.equal(stone.material.metalness, 0.9); assert.ok(text(stone.material).fragmentShader.includes('uCeramicTrim'));
  assert.equal(pot.material.metalness, 0); assert.ok(!text(pot.material).fragmentShader.includes('uCeramicTrim'));
  look.set(false); assert.equal(stone.material.color.getHexString(), 'ffffff'); assert.equal(stone.material.roughness, 1); assert.equal(stone.material.metalness, 0); look.dispose();
});
void test('glaze knows how near what holds the panes is, whatever cell of the search a point falls in', () => {
  const row = (count: number, x: (i: number) => number) => ({ count, at: (i: number, out: Float64Array) => { out[0] = x(i); out[1] = -3; out[2] = 7; } });
  const near = (others: ReturnType<typeof row>[]) => { const step = sliced(beside(row(100, (i) => -2 + 0.04 * i), others, 0.35)); assert.ok(step()); return step.value!; };
  assert.ok(near([]).every((v) => v === 0));
  near([row(1, () => 0.5), row(1, () => -1.02)]).forEach((v, i) => { const x = -2 + 0.04 * i; assert.ok(Math.abs(v - Math.max(0, 1 - Math.min(Math.abs(x - 0.5), Math.abs(x + 1.02)) / 0.35)) < 1e-5, `${x}: ${v}`); });
});
