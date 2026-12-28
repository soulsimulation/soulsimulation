// Y1 / XP7: god kit surfaces. Offline mesher/material/shader-text tests; no renderer, network or test server.
import { rippleMaterial } from '../fx/water.ts';
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import * as THREE from 'three';
import { kitArgs, materialEnum, KIT_PATTERNS, type KitProgramArgs } from '@souls/generators';
import { CORE_KIT, WorldModel } from '@souls/world-compiler';
import { StaticBatchOwner } from '../rendering/StaticBatchOwner.ts';
import { SOFT_CUT } from './soft-cut.ts';
import { wornRoad } from './worn-road.ts';
import { buildKit } from './kit.mesh.ts';
import { MaterialLib } from './materials.ts';
import { KitSurfaceMaterial, KIT_PATTERN_ID, MATERIAL_SURFACE, kitSurface } from './kit-surfaces.ts';
import { applyWorldRealism, GOD_SURFACE_KEY } from '../WorldEdenRealism.ts';
/** The shared surface program's text on 25 Dec 2026, before `weathered`. A change to it on purpose changes these. */
const GOD_TEXT = { vertex: 'fabaaf17ec2da7ad', fragment: 'd2adf1380f171600' };

type M = THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
const kit = (s: Record<string, unknown>[], v = 2, extra: Record<string, unknown> = {}) => kitArgs.parse({ v, round: 0, ...extra, shapes: s.map(sh => ({ kind: 'box', at: [0, 0.5, 0], size: [1, 1, 1], ...sh })) });
const draw = (a: KitProgramArgs, lib = new MaterialLib()) => buildKit(a, { materials: lib, tint: (_k, fallback) => fallback, params: {}, state: {} });
const meshes = (o: THREE.Object3D) => { const m: M[] = []; o.traverse(n => { if ((n as THREE.Mesh).isMesh) m.push(n as M); }); return m; };
const byName = (o: THREE.Object3D) => Object.fromEntries(meshes(o).map(m => [m.name, m]));
const surfaced = (m: M) => m.material instanceof KitSurfaceMaterial;
const compile = (material: THREE.Material) => {
  const lib = THREE.ShaderLib.standard;
  const shader = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: THREE.UniformsUtils.clone(lib.uniforms) } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0];
  material.onBeforeCompile(shader, {} as THREE.WebGLRenderer); return shader;
};
/** A tiny GLSL preprocessor for #ifdef/#ifndef/#else/#endif with one define set or not (enough for these blocks). */
function preprocess(src: string, defined: Set<string>) {
  const out: string[] = [], stack: boolean[] = [];
  for (const line of src.split('\n')) {
    const t = line.trim(), on = stack.every(Boolean);
    let m: RegExpMatchArray | null;
    if ((m = t.match(/^#ifdef\s+(\w+)/))) stack.push(defined.has(m[1]));
    else if ((m = t.match(/^#ifndef\s+(\w+)/))) stack.push(!defined.has(m[1]));
    else if (/^#if\b/.test(t)) stack.push(true);
    else if (/^#else\b/.test(t)) stack.push(!stack.pop());
    else if (/^#endif\b/.test(t)) { assert.ok(stack.length, 'unbalanced #endif'); stack.pop(); }
    else if (on) out.push(line);
  }
  assert.equal(stack.length, 0, 'unbalanced #if');
  return out.join('\n');
}

test('contract-1 kits and every library kit draw exactly as before: no surface material, no surface attribute', () => {
  for (const material of ['stone', 'wood', 'tile', 'fabric', undefined]) {
    for (const m of meshes(draw(kit([{ material }, { kind: 'cyl', at: [2, 1, 0], r: 0.4, h: 2, material }], 1)))) {
      assert.equal(surfaced(m), false); assert.equal(m.geometry.attributes.edenSurf, undefined);
      assert.deepEqual(Object.keys(m.geometry.attributes).sort(), ['color', 'normal', 'position']);
    }
  }
  const model = new WorldModel({ constants: { ground: 'land' }, seed: 'surfaces' });
  let kits = 0;
  for (const raw of CORE_KIT) {
    const d = model.defineDef(raw, 'core', 0);
    if (d.make.kind !== 'gen' || d.make.gen !== 'kit/2') continue;
    const parsed = kitArgs.safeParse(d.make.args); if (!parsed.success) continue;
    kits++;
    for (const m of meshes(draw(parsed.data))) { assert.equal(surfaced(m), false, d.name); assert.equal(m.geometry.attributes.edenSurf, undefined, d.name); }
  }
  assert.ok(kits > 50, `library kits checked: ${kits}`);
});

test('contract-2 kits without surfaces: true draw exactly as before; only an explicit pattern opts a shape in', () => {
  const shapes = [undefined, ...materialEnum.options].flatMap((material, i) => [{ material, at: [i * 2, 0.5, 0] }, { kind: 'cyl', size: undefined, material, at: [i * 2, 2, 0], r: 0.4, h: 1 }, { material, pattern: 'none', at: [i * 2, 4, 0] }]);
  const lib = new MaterialLib(), plain = draw(kit(shapes), lib);
  for (const m of meshes(plain)) {
    assert.equal(surfaced(m), false, m.name); assert.equal(m.geometry.attributes.edenSurf, undefined, m.name);
    assert.deepEqual(Object.keys(m.geometry.attributes).sort(), ['color', 'normal', 'position'], m.name);
    // The very material the pre-surface mesher asked for (same MaterialLib key, no surface part).
    const [, kind, level] = m.name.split(':');
    const asked = lib.get(kind as never, undefined, { vertexColors: true, glow: [0, 0.2, 0.4, 0.65, 1][Number(level)], vertexGlow: true, ...(kind === 'metal' ? { finish: 'kit-metal' as const } : {}) });
    assert.equal(m.material, kind === 'water' ? rippleMaterial(asked) : asked, m.name); // W2: water draws with its rippling copy
  }
  assert.deepEqual(meshes(plain).map(m => m.name).sort(), meshes(draw(kit(shapes, 2, { surfaces: false }))).map(m => m.name).sort());
  const o = byName(draw(kit([{ material: 'stone' }, { material: 'stone', pattern: 'ashlar', at: [2, 0.5, 0] }, { material: 'stone', pattern: 'none', at: [4, 0.5, 0] }, { pattern: 'stripes', at: [6, 0.5, 0] }])));
  assert.deepEqual(Object.keys(o).sort(), ['kit:paint:0:stripes', 'kit:stone:0', 'kit:stone:0:ashlar']);
  assert.equal(surfaced(o['kit:stone:0']), false); assert.equal(o['kit:stone:0'].geometry.attributes.position.count, 2 * 36, 'pattern none joins the flat draw');
  assert.deepEqual(o['kit:stone:0:ashlar'].material.userData.kitSurface, { cls: 'stone', pattern: 2 }); assert.ok(o['kit:paint:0:stripes'].geometry.attributes.edenSurf);
});

test('contract-2 kits with surfaces: true take the realism class of each material; paint, plastic, glass, water and glow stay flat', () => {
  const o = byName(draw(kit([
    { material: 'stone' }, { material: 'wood', at: [2, 0.5, 0] }, { material: 'tile', at: [4, 0.5, 0] }, { material: 'fabric', at: [6, 0.5, 0] },
    { at: [8, 0.5, 0] }, { material: 'plastic', at: [10, 0.5, 0] }, { material: 'glass', at: [12, 0.5, 0] }, { material: 'stone', glow: 0.3, at: [14, 0.5, 0] },
  ], 2, { surfaces: true })));
  assert.deepEqual(Object.keys(o).sort(), ['kit:fabric:0', 'kit:glass:0', 'kit:paint:0', 'kit:plastic:0', 'kit:stone:0', 'kit:stone:2', 'kit:tile:0', 'kit:wood:0']);
  for (const [name, cls] of [['kit:stone:0', 'stone'], ['kit:wood:0', 'wood'], ['kit:tile:0', 'roof'], ['kit:fabric:0', 'cloth']] as const) {
    assert.ok(surfaced(o[name]), name); assert.deepEqual(o[name].material.userData.kitSurface, { cls, pattern: 0 });
    const a = o[name].geometry.attributes.edenSurf; assert.equal(a.itemSize, 4); assert.equal(a.count, o[name].geometry.attributes.position.count);
  }
  for (const name of ['kit:paint:0', 'kit:plastic:0', 'kit:glass:0', 'kit:stone:2']) { assert.equal(surfaced(o[name]), false, name); assert.equal(o[name].geometry.attributes.edenSurf, undefined, name); }
  // Unchanged finishes: the surface keeps the material's declared roughness/metalness (kit metal included).
  assert.equal(o['kit:stone:0'].material.roughness, 0.92); assert.equal(o['kit:stone:2'].material.emissiveIntensity, 0.4);
  const metal = meshes(draw(kit([{ material: 'metal' }], 2, { surfaces: true })))[0].material; assert.ok(metal instanceof KitSurfaceMaterial); assert.equal(metal.metalness, 0.25); assert.equal(metal.roughness, 0.32);
});

test('patterns draw apart only when they change the surface; none flattens a material that has a class', () => {
  const o = byName(draw(kit([
    { material: 'stone' }, { material: 'stone', pattern: 'marble', at: [2, 0.5, 0] }, { material: 'stone', pattern: 'ashlar', at: [4, 0.5, 0] },
    { material: 'stone', pattern: 'none', at: [6, 0.5, 0] }, { pattern: 'none', at: [8, 0.5, 0] }, { at: [10, 0.5, 0] }, { pattern: 'stripes', at: [12, 0.5, 0] },
    { material: 'wood', pattern: 'planks', at: [14, 0.5, 0] }, { material: 'tile', pattern: 'shingles', at: [16, 0.5, 0] },
  ], 2, { surfaces: true })));
  assert.deepEqual(Object.keys(o).sort(), ['kit:paint:0', 'kit:paint:0:stripes', 'kit:stone:0', 'kit:stone:0:ashlar', 'kit:stone:0:marble', 'kit:stone:0:none', 'kit:tile:0:shingles', 'kit:wood:0:planks']);
  assert.equal(o['kit:paint:0'].geometry.attributes.position.count, 2 * 36, 'pattern none on paint joins the plain paint draw');
  assert.deepEqual(o['kit:stone:0:marble'].material.userData.kitSurface, { cls: 'stone', pattern: 1 });
  assert.deepEqual(o['kit:paint:0:stripes'].material.userData.kitSurface, { cls: 'generic', pattern: 5 });
  assert.deepEqual(o['kit:wood:0:planks'].material.userData.kitSurface, { cls: 'wood', pattern: 3 });
  assert.equal(surfaced(o['kit:stone:0:none']), false); assert.equal(o['kit:stone:0:none'].geometry.attributes.edenSurf, undefined);
  for (const p of KIT_PATTERNS) if (p !== 'none') assert.ok(KIT_PATTERN_ID[p] > 0, p);
  for (const material of Object.keys(MATERIAL_SURFACE)) { assert.ok(kitSurface(material, 0, undefined, true), material); assert.equal(kitSurface(material, 0), null, material); }
});

test('surface coordinates are shape-local metres: they follow yaw, pitch, scale and mirrors, and x is the long side', () => {
  const at: [number, number, number] = [3, 1, -2];
  const local = (sh: Record<string, unknown>) => meshes(draw(kit([{ material: 'stone', at, ...sh }], 2, { surfaces: true })))[0].geometry.attributes.edenSurf as THREE.BufferAttribute;
  const plain = local({ size: [2, 1, 1] }), turned = local({ size: [2, 1, 1], yaw: 0.7, pitch: 0.4 });
  assert.deepEqual([...turned.array], [...plain.array], 'rotation is not baked into the surface coordinates');
  const xs = Array.from({ length: plain.count }, (_, i) => plain.getX(i));
  assert.ok(Math.abs(Math.max(...xs) - 1) < 1e-6 && Math.abs(Math.min(...xs) + 1) < 1e-6);
  const long = local({ size: [1, 1, 3] }), lx = Array.from({ length: long.count }, (_, i) => long.getX(i));
  assert.ok(Math.abs(Math.max(...lx) - 1.5) < 1e-6, 'a box longer in z is drawn with x along its length');
  const scaled = local({ size: [2, 1, 1], scale: [-2, 1, 1] }), sx = Array.from({ length: scaled.count }, (_, i) => scaled.getX(i));
  assert.ok(Math.abs(Math.max(...sx) - 2) < 1e-6 && Math.abs(Math.min(...sx) + 2) < 1e-6, 'scale (including a mirror) is applied');
  // One word per shape: seed in [0, .99) and, around round shapes, an even stripe count >= 8.
  const word = (a: THREE.BufferAttribute) => a.getW(0);
  assert.ok(word(plain) >= 0 && word(plain) < 0.99);
  for (let i = 1; i < plain.count; i++) assert.equal(plain.getW(i), word(plain));
  const cone = local({ kind: 'cone', size: undefined, r: 3, h: 2 }), ring = Math.floor(word(cone) + 1e-3);
  assert.ok(ring >= 8 && ring % 2 === 0, `ring ${ring}`); assert.equal(ring, 2 * Math.round(Math.PI * 3 / 0.4));
  assert.notEqual(word(local({ size: [2, 1, 1] })), word(local({ at: [0, 2, 0], size: [2, 1, 1] })), 'shapes differ by seed');
});

type V3 = [number, number, number];
const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross3 = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot3 = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = (a: V3): V3 => { const l = Math.hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };
/** Per surfaced triangle: the god shader's face normal (WorldEdenRealism: n = normalize(cross(dFdx L, dFdy L)) oriented
 *  by sign(dot(cross(dFdx W, dFdy W), N))). L and W are affine in screen space on one triangle, so both derivative
 *  crosses are the edge crosses times one shared Jacobian, whose sign cancels. Also the least-squares local->kit map. */
function shaderFaces(m: M) {
  const P = m.geometry.attributes.position, Nn = m.geometry.attributes.normal, S = m.geometry.attributes.edenSurf as THREE.BufferAttribute;
  const W = (i: number): V3 => [P.getX(i), P.getY(i), P.getZ(i)], L = (i: number): V3 => [S.getX(i), S.getY(i), S.getZ(i)];
  const mean = (f: (i: number) => V3) => { const s: V3 = [0, 0, 0]; for (let i = 0; i < P.count; i++) f(i).forEach((v, k) => { s[k] += v / P.count; }); return s; };
  const lm = mean(L), wm = mean(W), wl = new THREE.Matrix3().set(0, 0, 0, 0, 0, 0, 0, 0, 0), ll = wl.clone();
  for (let i = 0; i < P.count; i++) {
    const l = sub(L(i), lm), w = sub(W(i), wm);
    for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) { wl.elements[c * 3 + r] += w[r] * l[c]; ll.elements[c * 3 + r] += l[r] * l[c]; }
  }
  const A = wl.multiply(ll.invert()), faces: { n: V3; N: V3; kit: V3 }[] = [];
  for (let i = 0; i < P.count; i += 3) {
    const cl = cross3(sub(L(i + 1), L(i)), sub(L(i + 2), L(i))), cw = cross3(sub(W(i + 1), W(i)), sub(W(i + 2), W(i)));
    if (Math.hypot(...cw) < 1e-9) continue;
    const N = unit([0, 1, 2].reduce<V3>((s, k) => [s[0] + Nn.getX(i + k), s[1] + Nn.getY(i + k), s[2] + Nn.getZ(i + k)], [0, 0, 0]));
    const n = unit(cl).map(v => v * Math.sign(dot3(cw, N))) as V3, kit = new THREE.Vector3(...n).applyMatrix3(A).toArray() as V3;
    faces.push({ n, N, kit });
  }
  return { faces, det: A.determinant() };
}

test('the shader face normal points out of every surfaced triangle: long-z shapes, wedges, mirrors and rotations', () => {
  const cases: Record<string, unknown>[] = [
    { size: [3, 1, 1] }, { size: [1, 1, 3] }, { kind: 'wedge', size: [2, 1, 4] }, { kind: 'wedge', size: [4, 1, 2] },
    { size: [1, 1, 3], scale: [-1, 1, 1] }, { size: [1, 1, 3], scale: [1, 1, -2] }, { kind: 'wedge', size: [2, 1, 4], scale: [-1, 1, 1], yaw: 1.2 },
    { size: [1, 1, 3], yaw: 0.7, pitch: 0.4, roll: 0.3 }, { size: [3, 1, 1], yaw: -2.1, pitch: -0.5 }, { kind: 'rbox', size: [1, 0.5, 2.5], round: 0.1 },
    { kind: 'cyl', size: undefined, r: 0.5, h: 2 }, { kind: 'cone', size: undefined, r: 2, h: 1, pitch: 0.3 }, { kind: 'sphere', size: undefined, r: 1 },
    { kind: 'extrude', size: undefined, polygon: [[0, 0], [0.6, 0], [0.6, 2.5], [0, 2.5]], h: 0.3 },
  ];
  for (const sh of cases) {
    const label = JSON.stringify(sh), { faces, det } = shaderFaces(meshes(draw(kit([{ material: 'stone', pattern: 'ashlar', ...sh }])))[0]);
    assert.ok(det > 0, `${label}: the shape-local frame is a rotation of the kit frame (det ${det.toFixed(3)})`);
    assert.ok(faces.length >= 8, label);
    for (const f of faces) assert.ok(dot3(f.kit, f.N) > 0.5, `${label}: shader normal ${f.n.map(v => v.toFixed(2))} points into the shape (geometry normal ${f.N.map(v => v.toFixed(2))})`);
  }
  // The class looks read n.y: a top face reads up and a ridge along z keeps its slopes facing up.
  const ys = (sh: Record<string, unknown>) => shaderFaces(meshes(draw(kit([{ material: 'tile', ...sh }], 2, { surfaces: true })))[0]).faces.map(f => [f.N[1], f.n[1]]);
  for (const [N, n] of ys({ size: [1, 1, 3] })) if (N > 0.99) assert.ok(n > 0.99, `top face of a box longer in z reads n.y ${n}`);
  const slope = ys({ kind: 'wedge', size: [2, 1, 4] }).filter(([N]) => N > 0.5 && N < 0.99);
  assert.ok(slope.length > 0 && slope.every(([N, n]) => Math.abs(n - N) < 1e-3), `z-ridged wedge slope reads up: ${JSON.stringify(slope)}`);
});

test('moving roles keep their surfaces; clones made by looks and lights keep the shader', () => {
  const o = draw(kit([{ kind: 'cyl', size: undefined, r: 0.5, h: 0.2, material: 'wood', pattern: 'planks', role: 'wheel' }, { kind: 'box', material: 'stone', role: 'door', at: [2, 1, 0], size: [1, 2, 0.1] }], 2, { surfaces: true }));
  const ms = meshes(o); assert.equal(ms.length, 2);
  for (const m of ms) { assert.ok(surfaced(m)); assert.ok(m.geometry.attributes.edenSurf); assert.ok(m.parent?.name.startsWith('role:')); }
  const clone = ms[0].material.clone();
  assert.ok(clone instanceof KitSurfaceMaterial); assert.deepEqual(clone.userData.kitSurface, ms[0].material.userData.kitSurface);
  assert.equal(clone.customProgramCacheKey(), ms[0].material.customProgramCacheKey());
  assert.notEqual(new THREE.MeshStandardMaterial().customProgramCacheKey(), clone.customProgramCacheKey());
});

test('the god program binds no Eden textures, reads the surface attribute and carries class and pattern as uniforms', () => {
  const marble = meshes(draw(kit([{ material: 'stone', pattern: 'marble' }])))[0].material, shader = compile(marble);
  assert.match(shader.vertexShader, /^#define EDEN_GOD_SURFACE\n/); assert.match(shader.fragmentShader, /^#define EDEN_GOD_SURFACE\n/);
  assert.equal((shader.uniforms.edenPattern as THREE.IUniform).value, 1);
  assert.equal(((shader.uniforms.edenRealism as THREE.IUniform).value as THREE.Vector4).x, 9);
  const god = new Set(['EDEN_GOD_SURFACE']), v = preprocess(shader.vertexShader, god), f = preprocess(shader.fragmentShader, god);
  assert.match(v, /attribute vec4 edenSurf;/); assert.match(v, /vEdenL=edenSurf\.xyz/); assert.match(v, /vEdenH=\.8;/, 'no base fade from the kit frame');
  assert.doesNotMatch(f, /texture2D\(eden/, 'no Eden pattern texture is sampled in the god variant');
  assert.match(f, /if\(edenPattern>\.5\)/); assert.match(f, /roughnessFactor=clamp\(roughnessFactor\*edenRough/);
  // The native Eden realism variant is unchanged by the god blocks: textures still sampled, no surface attribute.
  const native = new THREE.MeshStandardMaterial({ color: '#888888' }), mesh = new THREE.Mesh(new THREE.BoxGeometry(), native); mesh.name = 'stone plinth';
  const root = new THREE.Group(); root.add(mesh); assert.equal(applyWorldRealism(root), 1);
  const ns = compile(native), nv = preprocess(ns.vertexShader, new Set()), nf = preprocess(ns.fragmentShader, new Set());
  assert.doesNotMatch(ns.fragmentShader, /#define EDEN_GOD_SURFACE/); assert.doesNotMatch(nv, /edenSurf/); assert.doesNotMatch(nf, /edenPattern|vEdenL/);
  assert.match(nf, /texture2D\(edenPatA/); assert.notEqual(native.customProgramCacheKey(), marble.customProgramCacheKey());
});

test('a pattern skips the class work, and the god program carries no terrain, flower, skin or water branch', () => {
  const god = preprocess(compile(meshes(draw(kit([{ material: 'stone', pattern: 'ashlar' }])))[0].material).fragmentShader, new Set(['EDEN_GOD_SURFACE']));
  const native = new THREE.MeshStandardMaterial(), mesh = new THREE.Mesh(new THREE.BoxGeometry(), native); mesh.name = 'stone plinth';
  const root = new THREE.Group(); root.add(mesh); applyWorldRealism(root);
  const nf = preprocess(compile(native).fragmentShader, new Set());
  for (const branch of ['if(cls<1.5){', 'else if(cls<2.5){', 'else if(cls<5.5){', 'else if(cls<12.5){', 'else if(cls>14.5){']) {
    assert.ok(!god.includes(branch), `god program has no ${branch}`); assert.ok(nf.includes(branch), `native keeps ${branch}`);
  }
  // The pattern block heads the class chain: `if(edenPattern>.5){…}else if(cls<3.5){…}…`.
  const head = god.indexOf('if(edenPattern>.5){'), soil = god.indexOf('if(cls<3.5){');
  assert.ok(head > 0 && soil > head, 'pattern block precedes the class chain');
  assert.match(god.slice(head, soil).replace(/\/\/[^\n]*/g, ''), /}else\s*$/, 'the class chain is the else of the pattern block');
});

test('?surfaces=0 turns every god surface off', async () => {
  const saved = (globalThis as { location?: unknown }).location;
  (globalThis as { location?: unknown }).location = { search: '?surfaces=0' };
  try {
    const fresh = './kit-surfaces.ts?surfaces-off', off = await import(fresh) as typeof import('./kit-surfaces.ts'); // a second module instance
    assert.equal(off.kitSurface('stone', 0, 'marble'), null); assert.equal(off.kitSurface('wood', 0, undefined, true), null);
    assert.equal(off.kitSurfaceSuffix({ kind: 'box', at: [0, 0, 0], material: 'stone', pattern: 'marble' }), '');
  } finally { (globalThis as { location?: unknown }).location = saved; }
});

const sha = (s: string) => createHash('sha256').update(s).digest('hex').slice(0, 16);
test('#10723: a weathered kit has programs of its own, and no other surface program changes by a letter', () => {
  // Every pattern another world uses compiles to the text and under the key it had before `weathered`.
  const others = ['marble', 'ashlar', 'planks', 'shingles', 'stripes'].map((pattern) => meshes(draw(kit([{ material: 'stone', pattern }])))[0].material);
  for (const m of others) { const s = compile(m); assert.equal(sha(s.vertexShader), GOD_TEXT.vertex); assert.equal(sha(s.fragmentShader), GOD_TEXT.fragment); assert.equal(m.customProgramCacheKey(), GOD_SURFACE_KEY); assert.doesNotMatch(s.fragmentShader, /oldNoise/); }
  const old = byName(draw(kit([{ material: 'metal', pattern: 'weathered' }, { material: 'wood', pattern: 'weathered', at: [3, 1, 0] }, { material: 'ceramic', pattern: 'weathered', at: [0, 1, 0.6], size: [1.4, 0.8, 0.03] }, { material: 'leaf', pattern: 'weathered', kind: 'sphere', size: undefined, r: 1 }])));
  assert.deepEqual(Object.keys(old).sort(), ['kit:leaf:0:weathered', 'kit:paint:0:weathered'], 'whatever its materials: one draw, and one for leaves');
  const worn = old['kit:paint:0:weathered'], leaves = old['kit:leaf:0:weathered'], keys = new Set([GOD_SURFACE_KEY, worn.material.customProgramCacheKey(), leaves.material.customProgramCacheKey()]); assert.equal(keys.size, 3);
  for (const m of [worn, leaves]) {
    const god = preprocess(compile(m.material).fragmentShader, new Set(['EDEN_GOD_SURFACE'])); assert.match(god, /float oldNoise\(/); assert.doesNotMatch(god, /pat<1\.5|texture2D\(eden/);
    let deep = 0; for (const c of god) { deep += c === '{' ? 1 : c === '}' ? -1 : 0; assert.ok(deep >= 0); } assert.equal(deep, 0, 'its brackets close');
    assert.equal(m.material.userData.batchSafeShader, true); assert.equal(m.geometry.attributes.edenSurf.itemSize, 4);
  }
  assert.ok(compile(worn.material).fragmentShader.includes('#undef EDEN_DETAIL_PARS\n#include <normal_fragment_maps>'), 'not the page\'s mottle over its own'); assert.ok(!compile(leaves.material).fragmentShader.includes('#undef EDEN_DETAIL_PARS'));
  assert.doesNotMatch(compile(worn.material).fragmentShader, /hole<mix/); assert.match(compile(leaves.material).fragmentShader, /discard/);
  // Where the page has its night, a pane may be lit; elsewhere it reads nothing of it.
  assert.doesNotMatch(compile(worn.material).fragmentShader, /#define OLD_NIGHT/);
  const lib = THREE.ShaderLib.standard, dusk = { vertexShader: lib.vertexShader, fragmentShader: lib.fragmentShader, uniforms: { ...THREE.UniformsUtils.clone(lib.uniforms), uEdenNight: { value: new THREE.Vector4() }, uEdenWindows: { value: new THREE.Vector4() } } } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0];
  worn.material.onBeforeCompile(dusk, {} as THREE.WebGLRenderer); assert.match(dusk.fragmentShader, /#define OLD_NIGHT\nuniform vec4 uEdenWindows;/); assert.match(dusk.fragmentShader, /totalEmissiveRadiance\+=oldGlow;/);
  // A pane carries metres from its own middle and its half size in centimetres; the rest the kit's metres.
  const S = worn.geometry.attributes.edenSurf, P = worn.geometry.attributes.position; let panes = 0;
  for (let i = 0; i < S.count; i++) if (Math.floor(S.getW(i)) === 10) { panes++; assert.ok(Math.abs(S.getZ(i) * 1e4 - (70 + 1000 * 40)) < 0.01); assert.ok(S.getZ(i) < 10, 'small, or its rounding is as wide as a pixel'); assert.ok(Math.abs(Math.abs(S.getX(i)) - 0.7) < 1e-6); } else assert.ok(Math.abs(S.getY(i) - P.getY(i)) < 1e-6);
  assert.equal(panes, 36);
});

test('#10723: painted steel shows as much rust from 2,000 m as from near by', async () => {
  // the shader's own three lines, run here on the noise it is given (weathered.ts NOISE and the lines that make broad, mid, fine and grit)
  const { WEATHER } = await import('./weathered.ts'), from = WEATHER.indexOf('float fray='), lines = WEATHER.slice(from, WEATHER.indexOf('shine=', from)).replace(/\/\/.*$/gm, '').replace(/\bfloat /g, 'let ').replace(/rust=max/, 'let rust=max');
  const clamp = (x: number) => Math.min(1, Math.max(0, x)), mix = (a: number, b: number, t: number) => a + (b - a) * t, smoothstep = (a: number, b: number, x: number) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); }, fract = (x: number) => x - Math.floor(x), mod = (x: number) => x - 512 * Math.floor(x / 512);
  const rustOf = new Function('broad', 'mid', 'fine', 'grit', 'h', 'px', 'min', 'max', 'mix', 'smoothstep', `${lines}; return rust;`) as (...a: unknown[]) => number;
  const hash = (x: number, y: number) => { let a = fract(mod(x) * 0.1031), b = fract(mod(y) * 0.113); const d = a * (b + 33.33) + b * (a + 33.33); a += d; b += d; return fract((a + b) * a * 7.13 + b); };
  const noise = (x: number, y: number, cell: number, px: number) => { const i = Math.floor(x / cell), j = Math.floor(y / cell), f = smoothstep(0, 1, x / cell - i), g = smoothstep(0, 1, y / cell - j); return mix(mix(mix(hash(i, j), hash(i + 1, j), f), mix(hash(i, j + 1), hash(i + 1, j + 1), f), g), 0.5, smoothstep(0.35, 1, px / cell)); };
  const share = (px: number, low: boolean) => { let sum = 0, n = 0; for (let k = 0; k < 20_000; k++) {
    const x = 100 + ((k * 0.7548776662) % 1) * 800, h = low ? 0.2 * ((k * 0.5698402909) % 1) : 1 + 1.6 * ((k * 0.5698402909) % 1), y = h + 0.3, broad = noise(x, y, 2.3, px), mid = noise(0.8 * x - 0.6 * y + broad * 1.1 + 31, 0.6 * x + 0.8 * y - broad * 0.8 + 31, 0.55, px);
    const fine = noise(0.6 * x - 0.8 * y + (mid - 0.5) * 0.32 + 7, 0.8 * x + 0.6 * y - (mid - 0.5) * 0.26 + 7, 0.09, px), grit = noise(0.8 * x + 0.6 * y + (fine - 0.5) * 0.04 + 3, -0.6 * x + 0.8 * y + (fine - 0.5) * 0.05 + 3, 0.018, px);
    sum += rustOf(broad, mid, fine, grit, h, px, Math.min, Math.max, mix, smoothstep); n++; } return sum / n; };
  // px: metres a pixel covers, 4 mm a few steps away, about 0.86 m from 1,000 m, 1.7 m from 2,000 m
  for (const low of [false, true]) { const near = share(0.004, low); assert.ok(near > 0.08 && near < 0.55, `${near}`); for (const px of [0.05, 0.1, 0.2, 0.3, 0.4, 0.6, 0.86, 1.2, 1.7]) assert.ok(Math.abs(share(px, low) - near) < 0.03, `${low ? 'by the ground' : 'higher up'}, ${px} m a pixel: ${share(px, low).toFixed(3)}, near by ${near.toFixed(3)}`); }
});
test('#10723: a flat spray of leaves carries its own plane and reach, and is lit as a part of a round bush', async () => {
  const { weatheredAttribute } = await import('./weathered.ts'), sh = { kind: 'cone', material: 'leaf', pattern: 'weathered', at: [2.25, 1, -0.1], r: 1.55, h: 0.03, segments: 4, yaw: -0.3, pitch: 1.77 } as never as Parameters<typeof weatheredAttribute>[0];
  const g = new THREE.ConeGeometry(1.55, 0.03, 4, 1).toNonIndexed(); g.applyMatrix4(new THREE.Matrix4().compose(new THREE.Vector3(2.25, 1, -0.1), new THREE.Quaternion().setFromEuler(new THREE.Euler(1.77, -0.3, 0, 'YXZ')), new THREE.Vector3(1, 1, 1)));
  const a = weatheredAttribute(sh, g), normal = g.attributes.normal; let most = 0; assert.ok(a.count / 3 <= 12, `${a.count / 3} triangles`);
  for (let i = 0; i < a.count; i++) { most = Math.max(most, Math.hypot(a.getX(i), a.getY(i))); assert.ok(Math.abs(a.getZ(i) - 1.55 * Math.SQRT1_2) < 1e-5); assert.equal(Math.floor(a.getW(i)), 11); assert.ok(Math.abs(Math.hypot(normal.getX(i), normal.getY(i), normal.getZ(i)) - 1) < 1e-5); }
  assert.ok(Math.abs(most - 1.55) < 1e-3, 'its corners lie outside the round it is cut to'); assert.ok(normal.getY(0) !== normal.getY(1), 'not lit as a flat plate');
});

test('#10723: leaves give their pixels samples to share, in clones too, and leave the alpha of the picture alone; nothing else does', async () => {
  const { KitSurfaceMaterial, kitClassSurface: surface } = await import('./kit-surfaces.ts'), of = (cls: string) => { const m = new KitSurfaceMaterial(); m.userData.kitSurface = { ...surface(cls, true)! }; return m; };
  const leaf = of('leaf:0:weathered');
  for (const m of [leaf, leaf.clone()]) { assert.equal(m.alphaToCoverage, true); assert.equal(m.transparent, false); assert.deepEqual([m.blending, m.blendSrc, m.blendDst, m.blendSrcAlpha, m.blendDstAlpha], [THREE.CustomBlending, THREE.OneFactor, THREE.ZeroFactor, THREE.ZeroFactor, THREE.OneFactor]); }
  for (const m of [of('paint:0:weathered'), new KitSurfaceMaterial()]) { assert.equal(m.alphaToCoverage, false); assert.equal(m.blending, THREE.NormalBlending); }
});

test('#10723: the fan of a palm points away from the trunk, and its corners say that it is a fan', async () => {
  const { weatheredAttribute } = await import('./weathered.ts'), up = 0.4, a = 1.1, out = new THREE.Vector3(Math.cos(up) * Math.sin(a), Math.sin(up), Math.cos(up) * Math.cos(a));
  const sh = { kind: 'cone', material: 'grass', pattern: 'weathered', at: out.toArray(), r: 0.9, h: 0.03, segments: 4, yaw: a, pitch: -up } as never as Parameters<typeof weatheredAttribute>[0];
  const g = new THREE.ConeGeometry(0.9, 0.03, 4, 1).toNonIndexed(); g.applyMatrix4(new THREE.Matrix4().compose(out, new THREE.Quaternion().setFromEuler(new THREE.Euler(-up, a, 0, 'YXZ')), new THREE.Vector3(1, 1, 1)));
  const at = weatheredAttribute(sh, g), p = g.attributes.position;
  for (let i = 0; i < at.count; i++) { assert.equal(Math.floor(at.getW(i)), 12); assert.ok(Math.abs(new THREE.Vector3().fromBufferAttribute(p, i).dot(out) - 1 - at.getY(i)) < 1e-4, 'its own y is the way out from the trunk'); }
});

test('#10723: a phone draws a weathered kit with the program every plain kit has, letter by letter, in one draw; leaves are blobs and blades there, not flat squares', () => {
  const page = globalThis as unknown as { window?: unknown; location?: unknown }, was = [page.window, page.location];
  const shapes = [{ material: 'metal' }, { material: 'wood', color: '#8a7a66', at: [3, 1, 0] }, ...[0, 1, 2, 3, 4, 5].map((t) => ({ kind: 'cone', material: 'leaf', at: [0, 3, 0], size: undefined, r: 1.4, h: 0.03, segments: 4, yaw: t / 2, pitch: t % 3 === 1 ? 0.62 : 1.4 })), { kind: 'cone', material: 'grass', at: [0, 5, 1], size: undefined, r: 0.9, h: 0.03, segments: 4, pitch: -0.4 }].map((s) => ({ ...s, pattern: 'weathered' }));
  const computer = meshes(draw(kit(shapes))); let phone: M[];
  try { page.window = globalThis; page.location = { search: '?quality=phone' }; phone = meshes(draw(kit(shapes))); } finally { [page.window, page.location] = was; if (was[0] === undefined) delete page.window; if (was[1] === undefined) delete page.location; }
  assert.deepEqual(computer.map((m) => m.name).sort(), ['kit:leaf:0:weathered', 'kit:paint:0:weathered']); assert.deepEqual(phone.map((m) => m.name), ['kit:paint:0']);
  const [m] = phone, plain = meshes(draw(kit([{}])))[0]; assert.equal(surfaced(m), false); assert.equal(m.geometry.attributes.edenSurf, undefined); assert.equal(m.material.customProgramCacheKey(), plain.material.customProgramCacheKey());
  const text = compile(m.material), same = compile(plain.material); assert.equal(sha(text.fragmentShader), sha(same.fragmentShader)); assert.equal(sha(text.vertexShader), sha(same.vertexShader)); assert.equal(m.material.alphaToCoverage, false); assert.equal(m.material.transparent, false);
  m.geometry.computeBoundingBox(); const p = m.geometry.attributes.position; assert.ok(p.count / 3 <= 90, `${p.count / 3} triangles`); for (let i = 0; i < p.count * 3; i++) assert.ok(Number.isFinite(p.array[i]));
});

test('#10723: patterned things and old streets are joined into one draw; only what is cut softly asks for the picture\'s samples first', async () => {
  const joined = async (all: THREE.Mesh[]) => { const scene = new THREE.Scene(), root = new THREE.Group(); scene.add(root); all.forEach((m, i) => { m.position.x = i * 2; m.castShadow = true; root.add(m); }); scene.updateMatrixWorld(true);
    const owner = new StaticBatchOwner(scene); await owner.prepare([root], { generation: 1 }); let apart = 0; owner.withRender(() => { apart = all.filter((m) => m.visible).length; }); const { batches } = owner.inspection(); owner.dispose(); return [batches, apart]; };
  const lib = new MaterialLib(), six = (pattern: string) => Array.from({ length: 6 }, () => meshes(draw(kit([{ material: pattern === 'planks' ? 'wood' : 'stone', pattern }]), lib))[0]);
  for (const pattern of ['marble', 'planks', 'weathered']) assert.deepEqual(await joined(six(pattern)), [1, 0], pattern);
  const street = (rut: number) => { const g = new THREE.PlaneGeometry(1, 1); g.setAttribute('color', new THREE.BufferAttribute(new Float32Array(12).fill(1), 3)); g.setAttribute('roadIn', new THREE.BufferAttribute(new Float32Array(4), 1)); return new THREE.Mesh(g, wornRoad([0.2, 0.2, 0.2], 0.6, rut)); };
  assert.deepEqual(await joined([0, 0, 0, 0].map(street)), [1, 0], 'streets');
  const none = THREE.Material.prototype.onBeforeRender, leaves = meshes(draw(kit([{ material: 'leaf', pattern: 'weathered', kind: 'sphere', size: undefined, r: 0.5 }]), lib))[0].material, plain = six('marble')[0].material;
  assert.equal(plain.onBeforeRender, none); assert.equal((street(0).material as THREE.Material).onBeforeRender, none);
  for (const m of [leaves, leaves.clone(), street(1).material as THREE.Material]) { SOFT_CUT.value = 0.5; m.onBeforeRender({ getRenderTarget: () => ({ samples: 4 }) } as never, null!, null!, null!, null!, null!); assert.equal(SOFT_CUT.value, 0.12); }
  const own = () => {}; plain.onBeforeRender = own; assert.equal(plain.onBeforeRender, own, 'whoever sets one of its own has it');
});
test('#10723: every spray of leaves and every fan of a palm is cut by its own number, not all alike', () => {
  const leaves = meshes(draw(kit([0, 1, 2, 3, 4, 5].map((i) => ({ material: 'leaf', pattern: 'weathered', kind: 'cone', segments: 4, h: 0.05, size: undefined, r: 0.5, at: [i * 0.8, 1 + i * 0.1, i % 2] })))))[0], text = compile(leaves.material).fragmentShader;
  assert.doesNotMatch(text, /fract\(ring\)/, 'a whole number has none'); assert.equal(text.match(/vEdenKS\.y\*97\./g)?.length, 3);
  const w = leaves.geometry.attributes.edenSurf, own = new Set(Array.from({ length: w.count }, (_, i) => Math.round((w.getW(i) % 1) * 1e3))); assert.ok(own.size > 3, `${own.size} numbers`);
});
